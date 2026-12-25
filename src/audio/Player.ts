import type { AudioOutput } from '#audio/AudioOutput'
import { Channel, type ChannelOptions } from '#audio/Channel'
import type { SoundCache } from '#audio/SoundCache'
import type { Mix } from '#domain/Mix'
import type { PlayableTrack } from '#domain/Track'

export interface SoundEvents {
  onState: () => void
  onError: (error: Error) => void
}
/** One go at playing the mix */
interface Run {
  readonly mix: Mix
  /** Mix second it began at, and the context time of that moment */
  readonly from: number
  readonly startedAt: number
  readonly channels: Map<number, Channel>
  readonly requested: Set<number>
}
/** Seconds ahead of the playhead at which a track is loaded */
const AHEAD = 45

/** Plays the mix. Everything is scheduled ahead of time, so it stays right when the window is hidden */
export class Player {
  readonly #output: AudioOutput
  readonly #sounds: SoundCache
  readonly #events: SoundEvents
  #run: Run | null = null
  #loading = false
  /** Raised by every start and stop: whatever was being loaded for an older one is ignored */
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
    return this.#loading
  }
  get active(): boolean {
    return this.playing || this.loading
  }
  /** Mix second being heard */
  get position(): number {
    return this.#run ? Math.max(this.#run.from, this.#run.from + this.#output.now - this.#run.startedAt) : 0
  }

  /** Keeping the key takes seconds a track, so what is likely to be played next is made ready beforehand */
  warm(mix: Mix, tracks: readonly PlayableTrack[]): void {
    if (this.active) return
    this.#sounds.keepOnly(mix, tracks)
    // An error is reported when the track is really played
    for (const track of tracks) this.#sounds.get(mix, track).catch(() => undefined)
  }

  async play(mix: Mix, from: number): Promise<void> {
    this.stop()
    const attempt = ++this.#attempt
    this.#loading = true
    this.#events.onState()
    try {
      await this.#output.wake()
      const now = [...mix.clips.keys()].filter((j) => mix.clips[j].start <= from + 0.5 && mix.clips[j].end > from),
        buffers = await Promise.all(now.map((j) => this.#sounds.get(mix, mix.clips[j].track)))
      if (attempt !== this.#attempt) return
      this.#loading = false
      const run = {
        mix,
        from,
        startedAt: this.#output.now + 0.08,
        channels: new Map<number, Channel>(),
        requested: new Set<number>(),
      }
      this.#run = run
      for (const [i, j] of now.entries()) this.#launch(run, j, buffers[i])
      this.#timer = setInterval(() => this.#loadAhead(run), 500)
      this.#loadAhead(run)
    } catch (error) {
      if (attempt === this.#attempt) {
        this.stop()
        this.#events.onError(error as Error)
      }
    }
    this.#events.onState()
  }

  /** The EQ or a swap changed */
  redraw(): void {
    if (!this.#run) return
    const { mix, channels, startedAt, from } = this.#run,
      soon = this.#output.now + 0.03,
      heard = from + soon - startedAt
    for (const [j, channel] of channels) {
      const { start, end } = mix.clips[j]
      if (heard < end) channel.redraw(Math.max(soon, startedAt + start - from), Math.max(heard, start))
    }
  }

  stop(): void {
    this.#attempt++
    clearInterval(this.#timer)
    const was = this.active
    for (const channel of this.#run?.channels.values() ?? []) channel.stop()
    this.#run = null
    this.#loading = false
    if (was) this.#events.onState()
  }

  /** One clip's sound, ready to start; also into an offline context, to measure it */
  channel(options: ChannelOptions): Channel {
    return new Channel(options)
  }

  #launch(run: Run, j: number, buffer: AudioBuffer): void {
    const { start, end } = run.mix.clips[j],
      // A track that loaded late joins at the right place instead of late
      from = Math.max(start, run.from, run.from + this.#output.now + 0.05 - run.startedAt)
    if (from >= end - 0.05) return
    const channel = this.channel({
      context: this.#output.context,
      mix: run.mix,
      index: j,
      buffer,
      output: this.#output.input,
    })
    channel.start(run.startedAt + from - run.from, from)
    run.channels.set(j, channel)
  }
  #loadAhead(run: Run): void {
    if (run !== this.#run) return
    const { mix } = run,
      now = this.position
    if (now >= mix.total) {
      this.stop()
      return
    }
    const near = [...mix.clips.keys()].filter((j) => mix.clips[j].end >= now && mix.clips[j].start <= now + AHEAD)
    for (const j of near) if (!run.channels.has(j) && !run.requested.has(j)) void this.#join(run, j)
    this.#sounds.keepOnly(
      mix,
      near.map((j) => mix.clips[j].track)
    )
  }
  async #join(run: Run, j: number): Promise<void> {
    run.requested.add(j)
    try {
      const buffer = await this.#sounds.get(run.mix, run.mix.clips[j].track)
      if (run === this.#run) this.#launch(run, j, buffer)
    } catch (error) {
      if (run === this.#run) this.#events.onError(error as Error)
    }
  }
}
