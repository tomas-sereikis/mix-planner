import type { SoundEvents } from '#audio/Player'
import type { SoundCard, SoundOwner } from '#audio/SoundCard'
import type { Track } from '#domain/Track'

/** A third in, a club track is usually past its intro */
const DEFAULT_PLACE = 0.33

/** Quick listening to one library track, outside the mix */
export class Audition implements SoundOwner {
  readonly #card: SoundCard
  readonly #events: SoundEvents
  #track: Track | null = null
  #loading = false

  constructor(card: SoundCard, events: SoundEvents) {
    this.#card = card
    this.#events = events
  }

  get track(): Track | null {
    return this.#track
  }
  get loading(): boolean {
    return this.#loading
  }
  get playing(): boolean {
    return !!this.#track && !this.#loading
  }
  /** Seconds into the track */
  get position(): number {
    return this.playing ? this.#card.second : 0
  }
  get length(): number {
    return this.playing ? this.#card.total : (this.#track?.len ?? 0)
  }

  /** `place`: 0..1 of the track */
  async play(track: Track, place = DEFAULT_PLACE): Promise<void> {
    this.#loading = true
    this.#track = track
    this.#events.onState()
    const whole = { file: track.file, speed: '1', at: 0, from: 0, to: null, fades: [] }
    try {
      if (!(await this.#card.play(this, [whole], { share: place }))) return
      this.#loading = false
      this.#events.onState()
    } catch (error) {
      this.ended()
      this.#events.onError(error as Error)
    }
  }
  stop(): void {
    this.#card.stop(this)
    this.ended()
  }

  ended(): void {
    if (!this.#track) return
    this.#track = null
    this.#loading = false
    this.#events.onState()
  }
  failed(error: Error): void {
    this.#events.onError(error)
  }
}
