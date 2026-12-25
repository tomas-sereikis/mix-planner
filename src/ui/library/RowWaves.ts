import type { App } from '#app/App'
import type { Waveform } from '#app/TrackLibrary'
import type { Track } from '#domain/Track'
import { targetOf } from '#ui/dom'

/** Low, mid, high: colour and share of the height, as on the timeline */
const COLORS = [
  { color: '#2f6bff', height: 0.98 },
  { color: '#ff9a1f', height: 0.68 },
  { color: '#f4f4f4', height: 0.4 },
]
/** Passing over a row with the mouse does not load it yet, ms */
const REST = 120

/** Whole tracks as waveforms in the rows of the list: the blue shows where the bass and the drops are */
export class RowWaves {
  readonly #app: App
  readonly #rows: HTMLElement
  readonly #trackOf: (row: HTMLElement) => Track | undefined
  /** Only the last one asked for is loaded next, not every row the mouse went over */
  #next: Track | null = null
  #loading = false
  #timer: ReturnType<typeof setTimeout> | undefined

  constructor(app: App, rows: HTMLElement, trackOf: (row: HTMLElement) => Track | undefined) {
    this.#app = app
    this.#rows = rows
    this.#trackOf = trackOf
    rows.addEventListener('mouseover', (e) => {
      const row = targetOf(e, '.rw'),
        track = row && trackOf(row)
      clearTimeout(this.#timer)
      if (track) this.#timer = setTimeout(() => this.show(track), REST)
    })
    addEventListener('resize', () => this.paintAll())
  }

  /** Paints a track's row, once its waveform is known */
  show(track: Track): void {
    if (this.#app.library.overview(track)) return
    this.#next = track
    void this.#load()
  }
  /** Those known already, after the list was drawn anew */
  paintAll(): void {
    for (const row of this.#rows.querySelectorAll<HTMLElement>('.rw')) {
      const track = this.#trackOf(row),
        wave = track && this.#app.library.overview(track)
      if (wave) this.#paint(row, wave)
    }
  }

  async #load(): Promise<void> {
    if (this.#loading) return
    this.#loading = true
    while (this.#next) {
      const track = this.#next
      this.#next = null
      try {
        const wave = await this.#app.library.loadOverview(track),
          row = [...this.#rows.querySelectorAll<HTMLElement>('.rw')].find((r) => this.#trackOf(r) === track)
        if (row) this.#paint(row, wave)
      } catch {
        /* a file that cannot be read says so when it is played */
      }
    }
    this.#loading = false
  }
  #paint(row: HTMLElement, { bands }: Waveform): void {
    const canvas = row.querySelector('canvas'),
      context = canvas?.getContext('2d')
    if (!canvas || !context) return
    const width = Math.round(canvas.clientWidth * devicePixelRatio),
      height = Math.round(canvas.clientHeight * devicePixelRatio)
    canvas.width = width
    canvas.height = height
    for (const [k, band] of bands.entries()) {
      context.fillStyle = COLORS[k].color
      for (let x = 0; x < width; x++) {
        const level = band[Math.floor((x / width) * band.length)] / 99,
          tall = Math.max(1, level ** 1.3 * COLORS[k].height * height)
        context.fillRect(x, (height - tall) / 2, 1, tall)
      }
    }
  }
}
