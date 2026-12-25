import type { App } from '#app/App'
import { blurFocused, followMouse, targetOf } from '#ui/dom'
import type { ClipDrag } from '#ui/timeline/ClipDrag'
import { SlideDrag } from '#ui/timeline/SlideDrag'
import { SwapDrag } from '#ui/timeline/SwapDrag'
import type { Timeline } from '#ui/timeline/Timeline'
import { TrimDrag } from '#ui/timeline/TrimDrag'

/** Pixels the mouse may move and still be a click */
const CLICK = 3
const DOUBLE_CLICK = 350

/** One entry for every press on the timeline: buttons, edges, slides, the swap line, and plain clicks */
export class TimelineMouse {
  readonly #app: App
  readonly #timeline: Timeline
  #lastClick = -Infinity

  constructor(app: App, timeline: Timeline, content: HTMLElement) {
    this.#app = app
    this.#timeline = timeline
    content.addEventListener('mousedown', (e) => this.#press(e))
  }

  #press(event: MouseEvent): void {
    if (event.button || !this.#app.mix.clips.length) return
    event.preventDefault()
    blurFocused()
    const owner = targetOf(event, '[data-j]'),
      index = owner ? Number(owner.dataset.j) : -1,
      button = targetOf(event, 'u')
    if (button) button.onclick = () => this.#act(button, index, event.shiftKey)
    else if (targetOf(event, '#ruler')) this.#scrub(event)
    else this.#hold(event, index)
  }
  #act(button: HTMLElement, index: number, shift: boolean): void {
    const { mv: places, n: direction } = button.dataset
    if (places) this.#app.move(index, Number(places))
    else if (direction) this.#app.shiftGrid(index, Number(direction) * (shift ? 1 : 4))
    else this.#app.remove(index)
  }
  #scrub(event: MouseEvent): void {
    const { playback } = this.#app,
      play = this.#isDouble(event),
      go = (at: MouseEvent): void => {
        playback.head = this.#timeline.secondAt(at.clientX)
        this.#app.showPlayhead()
      }
    go(event)
    followMouse(go, () => playback.seek(playback.head, play))
  }
  /** A press that becomes a drag once the mouse moves, and is a click otherwise */
  #hold(event: MouseEvent, index: number): void {
    const drag = this.#dragFor(event, index),
      grip = targetOf(event, '.tm,.sw')
    let dragging = false
    followMouse(
      (move) => {
        const by = move.clientX - event.clientX
        if (!drag || (!dragging && Math.abs(by) <= CLICK)) return
        if (!dragging) this.#begin(drag, index)
        dragging = true
        drag.move(by / this.#timeline.scale, move.shiftKey)
        this.#timeline.draw()
      },
      (up) => {
        if (dragging) {
          document.body.style.cursor = ''
          drag?.finish()
          this.#app.changed()
        } else if (!grip) this.#click(up, index)
      }
    )
  }
  #dragFor(event: MouseEvent, index: number): ClipDrag | null {
    const { mix } = this.#app,
      edge = targetOf(event, '.tm')
    if (targetOf(event, '.sw')) return new SwapDrag(this.#app, index)
    if (edge) return new TrimDrag({ mix, timeline: this.#timeline, index, edge: edge.matches('.l') ? 'start' : 'end' })
    return index > 0 && targetOf(event, '.clip') ? new SlideDrag(mix, index) : null
  }
  #begin(drag: ClipDrag, index: number): void {
    if (!drag.keepsPlaying) this.#app.player.stop()
    if (index) this.#app.selected = index
    document.body.style.cursor = drag.cursor
  }
  #click(event: MouseEvent, index: number): void {
    const second = this.#timeline.secondAt(event.clientX)
    if (index >= 0) this.#app.select(index)
    this.#timeline.draw()
    this.#app.playback.seek(second, this.#isDouble(event))
  }
  #isDouble({ timeStamp }: MouseEvent): boolean {
    const double = timeStamp - this.#lastClick < DOUBLE_CLICK
    this.#lastClick = double ? -Infinity : timeStamp
    return double
  }
}
