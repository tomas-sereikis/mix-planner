import { clamp } from '#domain/math'

/** What stays in place: a mix second (null: the playhead) and its pixels from the left of the view */
export interface ZoomAnchor {
  second: number | null
  x: number
}
interface Zoomable {
  readonly element: HTMLElement
  readonly scale: number
  anchorAt(x: number): ZoomAnchor
  zoomTo(scale: number, anchor: ZoomAnchor): void
}
/** A gesture under way: where it began */
interface Grip {
  readonly scale: number
  readonly anchor: ZoomAnchor
}
interface WheelRun extends Grip {
  readonly clientX: number
  time: number
  zoom: number
}
/** Above 1 a pinch zooms faster than the fingers part */
const PINCH_POWER = 1.5
/** A pause this long, in ms, starts a new run of wheel steps */
const PAUSE = 250

/** Pinching: gesture events in the app's engine, Ctrl or ⌘ + wheel in others. Drawn once a frame */
export class ZoomGestures {
  readonly #target: Zoomable
  #pinch: Grip | null = null
  #wheel: WheelRun | null = null
  #next: (() => void) | null = null

  constructor(target: Zoomable) {
    this.#target = target
    // On the window: elsewhere on the page a pinch does nothing, instead of enlarging it
    addEventListener('gesturestart', (e) => {
      e.preventDefault()
      this.#pinch = this.#isOver(e) ? this.#grip(e.clientX) : null
    })
    addEventListener('gesturechange', (e) => this.#pinched(e))
    addEventListener('gestureend', (e) => {
      this.#pinched(e)
      this.#pinch = null
    })
    addEventListener('wheel', (e) => this.#wheeled(e), { passive: false })
  }

  #pinched(event: GestureEvent): void {
    event.preventDefault()
    if (!this.#pinch) return
    const { scale, anchor } = this.#pinch,
      wanted = scale * event.scale ** PINCH_POWER
    this.#draw(() => this.#target.zoomTo(wanted, anchor))
  }
  #wheeled(event: WheelEvent): void {
    if (!event.ctrlKey && !event.metaKey) {
      // Two fingers rarely move straight apart: no sliding during a pinch
      if (this.#pinch) event.preventDefault()
      return
    }
    event.preventDefault()
    if (this.#pinch || !this.#isOver(event)) return
    const run = this.#runOf(event)
    run.time = event.timeStamp
    run.zoom = clamp(run.zoom * Math.exp(-event.deltaY * 0.01), 0.3 / run.scale, 300 / run.scale)
    const wanted = run.scale * run.zoom
    this.#draw(() => this.#target.zoomTo(wanted, run.anchor))
  }
  /** One anchor for a whole run of steps: taken anew at each, rounding would let the picture creep away */
  #runOf(event: WheelEvent): WheelRun {
    const run = this.#wheel
    if (run && event.timeStamp - run.time <= PAUSE && Math.abs(event.clientX - run.clientX) <= 3) return run
    this.#wheel = { ...this.#grip(event.clientX), clientX: event.clientX, time: event.timeStamp, zoom: 1 }
    return this.#wheel
  }
  #grip(clientX: number): Grip {
    const { element, scale } = this.#target
    return { scale, anchor: this.#target.anchorAt(clientX - element.getBoundingClientRect().left) }
  }
  #isOver(event: Event): boolean {
    return event.target instanceof Node && this.#target.element.contains(event.target)
  }
  #draw(zoom: () => void): void {
    if (!this.#next)
      requestAnimationFrame(() => {
        this.#next?.()
        this.#next = null
      })
    this.#next = zoom
  }
}
