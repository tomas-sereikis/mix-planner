import { type Part, Score } from '#audio/Score'
import type { SoundCard, SoundOwner } from '#audio/SoundCard'
import type { Clip } from '#domain/Clip'
import type { Mix } from '#domain/Mix'

export interface SoundEvents {
  onState: () => void
  onError: (error: Error) => void
}
/** Milliseconds between two changes of the sound while something is dragged */
const REDRAW_EVERY = 30

/** Plays the mix. It may be edited meanwhile: what is heard goes on, and update() puts the rest right */
export class Player implements SoundOwner {
  readonly #card: SoundCard
  readonly #events: SoundEvents
  /** What is being heard */
  #score: Score | null = null
  /** The start being loaded */
  #loading: { from: number } | null = null
  #redrawing: ReturnType<typeof setTimeout> | undefined

  constructor(card: SoundCard, events: SoundEvents) {
    this.#card = card
    this.#events = events
  }

  get playing(): boolean {
    return !!this.#score
  }
  get loading(): boolean {
    return !!this.#loading
  }
  get active(): boolean {
    return this.playing || this.loading
  }
  /** Mix second being heard */
  get position(): number {
    return this.#score?.secondAt(this.#card.second) ?? 0
  }

  partsOf(mix: Mix): Part[] {
    return new Score(mix).parts
  }
  /** Keeping the key takes seconds a track, so what is likely to be played next is made ready beforehand */
  warm(mix: Mix, clips: readonly Clip[]): void {
    if (!this.active) this.#card.warm(new Score(mix, clips).parts)
  }
  async play(mix: Mix, from: number): Promise<void> {
    const score = new Score(mix)
    this.#score = null
    this.#loading = { from }
    this.#events.onState()
    try {
      if (!(await this.#card.play(this, score.parts, { second: mix.toClock(from) }))) return
      this.#score = score
    } catch (error) {
      this.#events.onError(error as Error)
    }
    this.#loading = null
    this.#events.onState()
  }
  /** The mix was edited, or replaced by undo. The old sound stays until the new is ready */
  async update(mix: Mix): Promise<void> {
    if (this.#loading) {
      await this.play(mix, Math.min(this.#loading.from, mix.total))
      return
    }
    if (!this.#score) return
    if (!mix.clips.length) {
      this.stop()
      return
    }
    this.#score.attach(mix)
    const score = new Score(mix)
    try {
      if (await this.#card.change(this, score.parts)) this.#score = score
    } catch (error) {
      this.#events.onError(error as Error)
    }
  }
  /** The EQ or a swap is being changed */
  redraw(mix: Mix): void {
    this.#redrawing ??= setTimeout(() => {
      this.#redrawing = undefined
      void this.update(mix)
    }, REDRAW_EVERY)
  }
  stop(): void {
    this.#card.stop(this)
    this.ended()
  }

  ended(): void {
    if (!this.active) return
    this.#score = null
    this.#loading = null
    this.#events.onState()
  }
  failed(error: Error): void {
    this.#events.onError(error)
  }
}
