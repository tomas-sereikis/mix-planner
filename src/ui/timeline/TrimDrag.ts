import type { Edge, Mix } from '#domain/Mix'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'
import type { Timeline } from '#ui/timeline/Timeline'

/** One edge of a track */
export class TrimDrag implements ClipDrag {
  readonly cursor = 'ew-resize'
  readonly keepsPlaying = false
  readonly #mix: Mix
  readonly #timeline: Timeline
  readonly #index: number
  readonly #edge: Edge
  /** As they were when the edge was taken: track second of the edge, and mix second of the clip */
  readonly #from: number
  readonly #start: number
  readonly #transitions: ReturnType<Mix['transitionsOf']>

  constructor({ mix, timeline, index, edge }: { mix: Mix; timeline: Timeline; index: number; edge: Edge }) {
    const clip = mix.clips[index]
    this.#mix = mix
    this.#timeline = timeline
    this.#index = index
    this.#edge = edge
    this.#from = edge === 'start' ? clip.in : clip.out
    this.#start = clip.start
    this.#transitions = mix.transitionsOf(index)
  }
  move({ seconds, coarse }: DragStep): void {
    const clip = this.#mix.clips[this.#index],
      rate = this.#mix.rate(clip.track)
    this.#mix.trim(this.#index, { edge: this.#edge, to: this.#from + seconds * rate, coarse })
    // The clip's place in the mix is kept, so the sound would slide under the pointer: the edge should move instead
    if (this.#edge === 'start')
      this.#timeline.holdAside(((clip.in - this.#from) / rate + this.#start - clip.start) * this.#timeline.scale)
  }
  finish(): void {
    this.#mix.settle(this.#index, this.#transitions)
    this.#timeline.release()
  }
}
