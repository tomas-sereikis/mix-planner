import type { Player } from '#audio/Player'
import type { Mix } from '#domain/Mix'
import { clamp } from '#domain/math'

interface PlaybackOptions {
  player: Player
  mix: () => Mix
  /** Index of the clip whose transition is selected */
  selected: () => number
  /** The playhead was moved, by playing or by hand */
  onMove: (playing: boolean) => void
}

/** The playhead and what is done with it: start, stop, jump */
export class Playback {
  readonly #player: Player
  readonly #mix: () => Mix
  readonly #selected: () => number
  readonly #onMove: (playing: boolean) => void
  #head = 0
  /** The playhead is held by the mouse: playing does not move it meanwhile */
  #held = false
  #restart: ReturnType<typeof setTimeout> | undefined
  #warming: ReturnType<typeof setTimeout> | undefined

  constructor({ player, mix, selected, onMove }: PlaybackOptions) {
    this.#player = player
    this.#mix = mix
    this.#selected = selected
    this.#onMove = onMove
  }

  /** Mix second of the playhead */
  get head(): number {
    return this.#head
  }
  set head(second: number) {
    this.#head = clamp(second, 0, this.#mix().total)
  }
  /** Sounding, loading, or about to start again after a tempo step */
  get wanted(): boolean {
    return this.#player.active || this.#restart !== undefined
  }

  start(): void {
    if (this.#mix().clips.length) void this.#player.play(this.#mix(), this.#head)
  }
  toggle(): void {
    if (this.#player.active) {
      this.#player.stop()
      return
    }
    if (this.#head >= this.#mix().total - 0.1) this.#head = 0
    this.start()
  }
  /** Drags the playhead; seek() lets go of it */
  scrub(second: number): void {
    this.#held = true
    this.head = second
    this.#onMove(false)
  }
  /** While playing it goes on from there; `play` starts it in any case */
  seek(second: number, play = false): void {
    this.#held = false
    this.head = second
    this.#onMove(false)
    if (this.#player.active || play) this.start()
    else this.warm()
  }
  /** Several quick steps of the tempo make one new start */
  startSoon(): void {
    this.#cancelRestart()
    this.#restart = setTimeout(() => this.start(), 350)
  }
  /** Makes ready the tracks at the playhead and at the selected transition */
  warm(): void {
    clearTimeout(this.#warming)
    this.#warming = setTimeout(() => {
      const mix = this.#mix(),
        selected = this.#selected(),
        near = mix.clips.filter(
          (c, j) => (c.start <= this.#head + 0.5 && c.end > this.#head) || j === selected - 1 || j === selected
        )
      this.#player.warm(
        mix,
        near.map((c) => c.track)
      )
    }, 400)
  }
  /** The player started, stopped or began loading */
  playerChanged(): void {
    if (this.#player.active) this.#cancelRestart()
    else this.warm()
    if (this.#player.playing) requestAnimationFrame(() => this.#tick())
  }

  #tick(): void {
    if (!this.#player.playing) return
    if (!this.#held) {
      this.head = this.#player.position
      this.#onMove(true)
    }
    requestAnimationFrame(() => this.#tick())
  }
  #cancelRestart(): void {
    clearTimeout(this.#restart)
    this.#restart = undefined
  }
}
