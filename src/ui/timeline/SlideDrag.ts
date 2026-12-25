import type { Clip } from '#domain/Clip'
import type { Mix } from '#domain/Mix'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'

/** A whole track, moved against the one before it */
export class SlideDrag implements ClipDrag {
  readonly cursor = 'grabbing'
  readonly keepsPlaying = false
  readonly #mix: Mix
  readonly #index: number
  readonly #start: number
  readonly #before: Clip
  readonly #end: Pick<Clip, 'out' | 'trimmed'>

  constructor(mix: Mix, index: number) {
    this.#mix = mix
    this.#index = index
    this.#start = mix.clips[index].start
    this.#before = mix.clips[index - 1]
    this.#end = { out: this.#before.out, trimmed: this.#before.trimmed }
  }
  move({ seconds, coarse }: DragStep): void {
    // Going far left cuts the end of the track before; coming back gives it back
    Object.assign(this.#before, this.#end)
    this.#mix.layout().slide(this.#index, this.#start + seconds, coarse)
  }
  finish(): void {
    /* nothing to put right */
  }
}
