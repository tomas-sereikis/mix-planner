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
/** Requests at once for those the backend has ready */
const AT_ONCE = 8

/**
 * Whole tracks as waveforms in the rows of the list: the blue shows where the bass and the drops are.
 * Rows in view get theirs at once if it was ever made; the others are made one by one, the one under the mouse first.
 */
export class RowWaves {
  readonly #app: App
  readonly #trackOf: (row: HTMLElement) => Track | undefined
  readonly #observer: IntersectionObserver
  readonly #visible = new Map<Track, HTMLElement>()
  /** Not made yet, or cannot be: asked for again only one by one */
  readonly #missing = new Set<Track>()
  readonly #failed = new Set<Track>()
  #hovered: Track | null = null
  #asking = 0
  #making = false

  constructor(app: App, rows: HTMLElement, trackOf: (row: HTMLElement) => Track | undefined) {
    this.#app = app
    this.#trackOf = trackOf
    this.#observer = new IntersectionObserver((entries) => this.#seen(entries), { root: rows, rootMargin: '100px' })
    rows.addEventListener('mouseover', (e) => {
      const row = targetOf(e, '.rw')
      this.#hovered = (row && trackOf(row)) ?? null
    })
    addEventListener('resize', () => {
      for (const [track, row] of this.#visible) this.#show(track, row)
    })
  }

  /** The list was drawn anew */
  watch(rows: Iterable<Element>): void {
    this.#observer.disconnect()
    this.#visible.clear()
    for (const row of rows) this.#observer.observe(row)
  }

  #seen(entries: IntersectionObserverEntry[]): void {
    for (const { target, isIntersecting } of entries) {
      const row = target as HTMLElement,
        track = this.#trackOf(row)
      if (!track) continue
      if (!isIntersecting) this.#visible.delete(track)
      else {
        this.#visible.set(track, row)
        this.#show(track, row)
      }
    }
    this.#load()
  }
  #show(track: Track, row: HTMLElement): void {
    const wave = this.#app.library.overview(track)
    if (wave) this.#paint(row, wave)
  }
  #load(): void {
    const { library } = this.#app,
      wanted = [...this.#visible.keys()].filter((t) => !library.overview(t) && !this.#failed.has(t)),
      unknown = wanted.filter((t) => !this.#missing.has(t))
    for (const track of unknown.slice(0, AT_ONCE - this.#asking)) void this.#ask(track)
    if (unknown.length || this.#asking || this.#making) return
    const next = wanted.find((t) => t === this.#hovered) ?? wanted.at(0)
    if (next) void this.#make(next)
  }
  async #ask(track: Track): Promise<void> {
    this.#asking++
    // Not asked for twice while under way
    this.#missing.add(track)
    await this.#fetch(track, true)
    this.#asking--
    this.#load()
  }
  async #make(track: Track): Promise<void> {
    this.#making = true
    await this.#fetch(track, false)
    this.#making = false
    this.#load()
  }
  async #fetch(track: Track, readyOnly: boolean): Promise<void> {
    try {
      await this.#app.library.loadOverview(track, readyOnly)
      const row = this.#visible.get(track)
      if (row) this.#show(track, row)
    } catch {
      // A file that cannot be read says so when it is played
      this.#failed.add(track)
    }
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
