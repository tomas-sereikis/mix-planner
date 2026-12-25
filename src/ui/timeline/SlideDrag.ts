import type { Mix } from '#domain/Mix'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'

/** A whole track, moved against the one before it */
export class SlideDrag implements ClipDrag {
  readonly cursor = 'grabbing'
  readonly keepsPlaying = false
  readonly #mix: Mix
  readonly #index: number
  readonly #start: number
  readonly #restore: () => void

  constructor(mix: Mix, index: number) {
    this.#mix = mix
    this.#index = index
    this.#start = mix.clips[index].start
    this.#restore = mix.remember()
  }
  move({ seconds, coarse }: DragStep): void {
    // Going far left cuts the end of the track before; coming back gives it back
    this.#restore()
    this.#mix.slide(this.#index, this.#start + seconds, coarse)
  }
  finish(): void {
    /* nothing to put right */
  }
}
