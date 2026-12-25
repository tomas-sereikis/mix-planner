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
  readonly #restore: () => void

  constructor({ mix, timeline, index, edge }: { mix: Mix; timeline: Timeline; index: number; edge: Edge }) {
    const clip = mix.clips[index]
    this.#mix = mix
    this.#timeline = timeline
    this.#index = index
    this.#edge = edge
    this.#from = edge === 'start' ? clip.in : clip.out
    this.#start = clip.start
    this.#restore = mix.remember()
  }
  move({ seconds, coarse }: DragStep): void {
    const clip = this.#mix.clips[this.#index],
      rate = this.#mix.rate(clip.track)
    this.#restore()
    this.#mix.trim(this.#index, { edge: this.#edge, to: this.#from + seconds * rate, coarse })
    // The first track always starts at 0, and there is no silence between tracks: then the sound would slide under the
    // pointer, and the picture is held aside instead
    if (this.#edge === 'start')
      this.#timeline.holdAside(((clip.in - this.#from) / rate + this.#start - clip.start) * this.#timeline.scale)
  }
  finish(): void {
    this.#timeline.release()
  }
}
