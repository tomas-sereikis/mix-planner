import type { App } from '#app/App'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'

/** The line where the bass changes over */
export class SwapDrag implements ClipDrag {
  readonly cursor = 'ew-resize'
  readonly keepsPlaying = true
  readonly #app: App
  readonly #index: number
  /** Seconds into the overlap */
  readonly #from: number

  constructor(app: App, index: number) {
    const clip = app.mix.clips[index]
    this.#app = app
    this.#index = index
    this.#from = clip.swap * app.mix.overlapSeconds(clip)
  }
  move({ seconds, coarse }: DragStep): void {
    this.#app.mix.setSwap(this.#index, this.#from + seconds, coarse)
    this.#app.player.redraw()
  }
  finish(): void {
    /* nothing to put right */
  }
}
