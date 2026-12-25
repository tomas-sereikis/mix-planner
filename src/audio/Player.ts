import type { AudioOutput } from '#audio/AudioOutput'
import { Channel, type ChannelOptions } from '#audio/Channel'
import type { SoundCache } from '#audio/SoundCache'
import type { Clip } from '#domain/Clip'
import type { Mix } from '#domain/Mix'
import { clamp } from '#domain/math'

export interface SoundEvents {
  onState: () => void
  onError: (error: Error) => void
}
/** One go at playing the mix */
interface Run {
  mix: Mix
  /** A mix second, and the context time at which it is heard */
  from: number
  startedAt: number
  readonly channels: Map<Clip, Channel>
  readonly requested: Set<Clip>
}
/** Seconds ahead of the playhead at which a track is loaded */
const AHEAD = 45

/**
 * Plays the mix. Everything is scheduled ahead of time, so it stays right when the window is hidden.
 * The mix may be edited meanwhile: what is heard goes on, and update() puts the rest right.
 */
export class Player {
  readonly #output: AudioOutput
  readonly #sounds: SoundCache
  readonly #events: SoundEvents
  #run: Run | null = null
  /** The start being loaded */
  #loading: { from: number } | null = null
  /** Raised by every start, stop and update: whatever was being loaded for an older one is ignored */
  #attempt = 0
  #timer: ReturnType<typeof setInterval> | undefined

  constructor(output: AudioOutput, sounds: SoundCache, events: SoundEvents) {
    this.#output = output
    this.#sounds = sounds
    this.#events = events
  }

  get run(): Readonly<Run> | null {
    return this.#run
  }
  get playing(): boolean {
    return !!this.#run
  }
  get loading(): boolean {
    return !!this.#loading
  }
  get active(): boolean {
    return this.playing || this.loading
  }
  /** Mix second being heard */
  get position(): number {
    const run = this.#run
    if (!run) return 0
    const heard = this.#heard(run)
    if (heard !== null) return heard
    const { total } = run.mix
    return clamp(Player.#placeAt(run, this.#output.now), Math.min(run.from, total), Math.max(run.from, total))
  }

  /** Keeping the key takes seconds a track, so what is likely to be played next is made ready beforehand */
  warm(mix: Mix, clips: readonly Clip[]): void {
    if (this.active) return
    this.#sounds.keepOnly(mix, clips)
    // An error is reported when the track is really played
    for (const clip of clips) this.#sounds.get(mix, clip).catch(() => undefined)
  }

  async play(mix: Mix, from: number): Promise<void> {
    this.stop()
    const attempt = ++this.#attempt
    this.#loading = { from }
    this.#events.onState()
    try {
      await this.#output.hold(this)
      await this.#load(mix, from)
      if (attempt !== this.#attempt) return
      this.#loading = null
      const run = {
        mix,
        from,
        startedAt: this.#output.now + 0.08,
        channels: new Map<Clip, Channel>(),
        requested: new Set<Clip>(),
      }
      this.#run = run
      this.#timer = setInterval(() => this.#loadAhead(run), 500)
      this.#loadAhead(run)
      // What is needed at once is loaded already and joins before anything else happens
      await Promise.all(this.#at(mix, from).map((clip) => this.#sounds.get(mix, clip)))
    } catch (error) {
      if (attempt === this.#attempt) {
        this.stop()
        this.#events.onError(error as Error)
      }
    }
    this.#events.onState()
  }

  /** The mix was edited, or replaced by undo. What still fits goes on without a break; the old sound stays until the new is ready */
  async update(mix: Mix): Promise<void> {
    if (this.#loading) {
      await this.play(mix, Math.min(this.#loading.from, mix.total))
      return
    }
    const run = this.#run
    if (!run) return
    if (!mix.clips.length) {
      this.stop()
      return
    }
    const attempt = ++this.#attempt
    this.#attach(run, mix)
    try {
      await this.#load(mix, this.position)
      if (attempt === this.#attempt) this.#arrange(run)
    } catch (error) {
      if (attempt !== this.#attempt) return
      run.requested.clear()
      this.#events.onError(error as Error)
    }
  }

  /** The EQ or a swap changed */
  redraw(): void {
    const run = this.#run
    if (!run) return
    const soon = this.#output.now + 0.03,
      { mix } = run,
      heard = mix.fromClock(mix.toClock(this.position) + 0.03)
    for (const [{ start, end }, channel] of run.channels)
      if (heard < end)
        channel.redraw(soon + Math.max(0, mix.toClock(start) - mix.toClock(heard)), Math.max(heard, start))
  }

  stop(): void {
    this.#attempt++
    clearInterval(this.#timer)
    const was = this.active
    for (const channel of this.#run?.channels.values() ?? []) channel.stop()
    this.#run = null
    this.#loading = null
    this.#output.release(this)
    if (was) this.#events.onState()
  }

  /** One clip's sound, ready to start; also into an offline context, to measure it */
  channel(options: ChannelOptions): Channel {
    return new Channel(options)
  }

  /** Told by the sound itself, so it holds also while the clips are being moved about. null: nothing sounds yet */
  #heard({ mix, channels }: Run): number | null {
    const now = this.#output.now,
      places = mix.clips.flatMap((clip) => {
        const channel = channels.get(clip)
        return channel?.soundingAt(now) ? [{ clip, second: channel.positionAt(now) }] : []
      }),
      place = places.find(({ clip, second }) => clip.covers(second)) ?? places.at(0)
    return place ? clamp(place.second, place.clip.start, place.clip.end) : null
  }
  /** Mix second at a context time */
  static #placeAt({ mix, from, startedAt }: Run, time: number): number {
    return mix.fromClock(mix.toClock(from) + time - startedAt)
  }
  /** Counts on from what is heard now */
  #rebase(run: Run): void {
    const heard = this.#heard(run)
    if (heard === null) return
    run.from = heard
    run.startedAt = this.#output.now
  }
  #at(mix: Mix, second: number): Clip[] {
    return mix.clips.filter((c) => c.start <= second + 0.5 && c.end > second)
  }
  async #load(mix: Mix, second: number): Promise<void> {
    await Promise.all(this.#at(mix, second).map((clip) => this.#sounds.get(mix, clip)))
  }
  /** Undo gives new clips: each channel goes over to the one with its track */
  #attach(run: Run, mix: Mix): void {
    if (run.mix === mix) return
    const channels = [...run.channels.values()]
    run.channels.clear()
    run.mix = mix
    for (const channel of channels) {
      const clip = mix.clips.find((c) => c.track === channel.clip.track && !run.channels.has(c))
      if (!clip) channel.stop()
      else {
        channel.attach(mix, clip)
        run.channels.set(clip, channel)
      }
    }
  }
  /** Keeps the channels that are right and starts the others anew */
  #arrange(run: Run): void {
    const now = this.#output.now,
      position = this.position
    this.#rebase(run)
    for (const [clip, channel] of run.channels) {
      if (run.mix.clips.includes(clip) && channel.isRight(now, position)) continue
      channel.stop()
      run.channels.delete(clip)
    }
    run.requested.clear()
    this.redraw()
    this.#loadAhead(run)
  }
  #launch(run: Run, clip: Clip, buffer: AudioBuffer): void {
    this.#rebase(run)
    const { start, end } = clip,
      // A track that loaded late joins at the right place instead of late
      from = Math.max(start, run.from, Player.#placeAt(run, this.#output.now + 0.05))
    if (from >= end - 0.05 || !run.mix.clips.includes(clip)) return
    const { context, input: output } = this.#output,
      channel = this.channel({ context, mix: run.mix, clip, buffer, output })
    channel.start(run.startedAt + run.mix.toClock(from) - run.mix.toClock(run.from), from)
    run.channels.set(clip, channel)
  }
  #loadAhead(run: Run): void {
    if (run !== this.#run) return
    const { mix } = run,
      now = this.position
    if (now >= mix.total) {
      this.stop()
      return
    }
    const near = mix.clips.filter((c) => c.end >= now && c.start <= now + AHEAD)
    for (const clip of near) if (!run.channels.has(clip) && !run.requested.has(clip)) void this.#join(run, clip)
    this.#sounds.keepOnly(mix, near)
  }
  async #join(run: Run, clip: Clip): Promise<void> {
    run.requested.add(clip)
    const attempt = this.#attempt
    try {
      const buffer = await this.#sounds.get(run.mix, clip)
      if (run === this.#run && attempt === this.#attempt) this.#launch(run, clip, buffer)
    } catch (error) {
      if (run === this.#run) this.#events.onError(error as Error)
    }
  }
}
