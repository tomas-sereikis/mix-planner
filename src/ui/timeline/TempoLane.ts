import type { App } from '#app/App'
import { clamp } from '#domain/math'
import { BAND_STYLES } from '#ui/timeline/bandStyles'

/** BPM shown above and below the starting tempo, and the room left around points that go further */
const AROUND = 20,
  MARGIN = 5
/** Pixels kept free above and below the line */
const PADDING = 14

interface Range {
  low: number
  high: number
}

/** The line of the master tempo over the whole mix, with its points */
export class TempoLane {
  readonly #app: App
  #range: Range = { low: 0, high: 1 }
  #height = 1

  constructor(app: App) {
    this.#app = app
  }

  html(top: number, height: number): string {
    const { mix } = this.#app,
      { color, label } = BAND_STYLES.tempo
    this.#height = height
    const dot = (second: number, index: number | null): string =>
      `<div class="tp ${index === null ? 'first' : ''}" ${index === null ? '' : `data-point="${index}"`} data-second="${second}" title="${label}: ${index === null ? 'the start, set at MASTER' : 'drag to change, double click removes'}"><span class="num">${mix.bpmAt(second).toFixed(1)}</span></div>`
    return (
      `<div id="tempo" style="--lv:${color};top:${top}px;height:${height}px"><svg><path class="line"/><path class="hit"><title>Press to add a point</title></path></svg>` +
      (mix.tempoPoints.length
        ? ''
        : '<em>Press the line to add a point, drag it to change the tempo, double click to remove it</em>') +
      dot(0, null) +
      mix.tempoPoints.map(({ second }, i) => dot(second, i)).join('') +
      '</div>'
    )
  }
  /** `xOf`: pixels of a mix second; `held`: a point is being dragged, so the scale has to stay */
  place(element: HTMLElement, xOf: (second: number) => number, held: boolean): void {
    const { mix } = this.#app,
      seconds = [0, ...mix.tempoPoints.map((p) => p.second)]
    if (!held) this.#range = this.#fit(seconds.map((s) => mix.bpmAt(s)))
    const corners = [
      ...[{ second: 0, bpm: mix.bpm }, ...mix.tempoPoints.map(({ second, point }) => ({ second, bpm: point.bpm }))],
      { second: mix.total, bpm: mix.bpmAt(mix.total) },
    ].map(({ second, bpm }) => [xOf(second), this.#yOf(bpm)])
    const path = `M${corners.map(([x, y]) => `${x} ${y}`).join('L')}`
    for (const line of element.querySelectorAll('path')) line.setAttribute('d', path)
    for (const [i, dot] of element.querySelectorAll<HTMLElement>('.tp').entries()) {
      dot.style.left = `${corners[i][0]}px`
      dot.style.top = `${corners[i][1]}px`
    }
  }
  /** Change of BPM for a move down by some pixels */
  change(down: number): number {
    return (-down / (this.#height - 2 * PADDING)) * (this.#range.high - this.#range.low)
  }
  /** Keeps a dragged point where it can be seen */
  limit(bpm: number): number {
    return clamp(bpm, this.#range.low, this.#range.high)
  }

  #fit(tempos: number[]): Range {
    const { bpm } = this.#app.mix
    return {
      low: Math.min(bpm - AROUND, ...tempos.map((t) => t - MARGIN)),
      high: Math.max(bpm + AROUND, ...tempos.map((t) => t + MARGIN)),
    }
  }
  #yOf(bpm: number): number {
    const { low, high } = this.#range
    return PADDING + ((high - bpm) / (high - low)) * (this.#height - 2 * PADDING)
  }
}
