import type { App } from '#app/App'

/** The part of the way to its place that the view goes in a frame */
const GLIDE = 0.15
/** ms after a press for which the view stands still, so that a second click falls on the same place */
const REST = 400

/** Runs the view along with the playhead, which stays in the middle, until the user scrolls away */
export class Follower {
  readonly #app: App
  readonly #element: HTMLElement
  #away = false
  /** Where the view is between two pixels: a slow glide would stop at whole ones */
  #place = 0
  /** Until when the view stands still */
  #resting = 0

  constructor(app: App, element: HTMLElement) {
    this.#app = app
    this.#element = element
    element.addEventListener('mousedown', () => (this.#resting = Infinity))
    addEventListener('mouseup', () => {
      if (this.#resting === Infinity) this.#resting = performance.now() + REST
    })
    element.addEventListener(
      'wheel',
      (e) => {
        if (e.ctrlKey || e.metaKey) return
        if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) this.leave()
      },
      { passive: true }
    )
  }

  /** The user scrolled away: following waits */
  get away(): boolean {
    return this.#away
  }
  leave(): void {
    const { follow, player, transport } = this.#app
    if (this.#away || !follow || !player.playing) return
    this.#away = true
    transport.showFollow()
  }
  return(): void {
    this.#away = false
    this.#app.transport.showFollow()
  }
  /** Where to scroll to in this frame with the playhead at `x` of the content; null: stay */
  next(x: number): number | null {
    const { follow, player } = this.#app
    if (!follow || this.#away || !player.playing || performance.now() < this.#resting) return null
    const { scrollLeft, clientWidth, scrollWidth } = this.#element,
      middle = Math.min(Math.max(0, x - clientWidth / 2), scrollWidth - clientWidth),
      way = middle - scrollLeft
    if (x < scrollLeft || x > scrollLeft + clientWidth) this.#place = middle
    // It never runs backwards: a playhead left of the middle comes there by itself
    else if (way <= 0) return null
    else {
      if (Math.abs(this.#place - scrollLeft) > 1) this.#place = scrollLeft
      this.#place += (middle - this.#place) * GLIDE
    }
    return this.#place
  }
}
