import type { App } from '#app/App'
import { clamp } from '#domain/math'
import { type Match, type SortBy, TrackSearch } from '#domain/TrackSearch'
import { blurFocused, byId, dropBrokenImages, plural, targetOf } from '#ui/dom'
import { LibraryFilters } from '#ui/library/LibraryFilters'
import { TrackDrag } from '#ui/library/TrackDrag'
import { TrackRow } from '#ui/library/TrackRow'

/** Rows shown at once; the rest is found by searching */
const MOST = 400

/** The library list: what fits after the last track, quick listening, and dragging into the mix */
export class LibraryBrowser {
  readonly #app: App
  readonly #filters: LibraryFilters
  readonly #row: TrackRow
  readonly #rows = byId('rows')
  readonly #headings = byId('cols')
  readonly #count = byId('count')
  #found: Match[] = []
  #current = 0
  #sort: SortBy = 'match'

  constructor(app: App) {
    this.#app = app
    this.#filters = new LibraryFilters(app, () => this.#reset())
    this.#row = new TrackRow(app.api)
    byId('reload').onclick = () => void app.reloadLibrary()
    this.#headings.onclick = (e) => {
      const column = targetOf(e, '[data-k]')?.dataset.k as SortBy | undefined
      if (!column) return
      // A second click goes back to the best match first
      this.#sort = this.#sort === column ? 'match' : column
      this.#reset()
    }
    this.#rows.onmousedown = (e) => this.#press(e)
    this.#rows.ondblclick = (e) => {
      if (targetOf(e, '.rw') && !targetOf(e, '.cv,.seek')) this.addCurrent()
    }
  }

  /** Index of the highlighted row */
  get current(): number {
    return this.#current
  }
  libraryChanged(): void {
    this.#filters.setTracks(this.#app.library.tracks)
  }
  /** Offers what fits after the last track of the mix */
  followMix(): void {
    this.#filters.match(this.#app.mix.clips.at(-1)?.track)
    this.#current = 0
  }
  stepKey(by: number): void {
    this.#filters.stepKey(by)
  }
  toggleKeyMode(): void {
    this.#filters.toggleKeyMode()
  }
  clearSearch(): void {
    this.#filters.clearSearch()
  }
  step(by: number): void {
    if (!this.#found.length) return
    this.#select(clamp(this.#current + by, 0, this.#found.length - 1))
    this.#rows.children[this.#current].scrollIntoView({ block: 'nearest' })
    // While listening, the arrows flip through the list by ear
    if (this.#app.audition.track) this.#listen(this.#current)
  }
  addCurrent(): void {
    const match = this.#found.at(this.#current)
    if (!match) return
    this.#app.audition.stop()
    this.#app.add(match.track)
  }
  /** Starts quick listening, or stops it on the track already heard */
  listenToCurrent(): void {
    this.#listen(this.#current)
  }

  render(): void {
    const found = new TrackSearch({ ...this.#filters.criteria, sort: this.#sort }).in(this.#app.library.tracks)
    this.#found = found.slice(0, MOST)
    this.#current = clamp(this.#current, 0, Math.max(0, this.#found.length - 1))
    this.#filters.render()
    this.#count.textContent = found.length > MOST ? `${MOST} of ${found.length}` : plural(found.length, 'track')
    this.#headings.innerHTML = TrackRow.headings(this.#sort)
    this.#rows.innerHTML =
      this.#found.map((match, i) => this.#row.html(match, i, i === this.#current)).join('') || this.#emptyNote()
    dropBrokenImages(this.#rows)
    this.showListening()
  }
  /** Marks the row being listened to and shows how far it is; a click on the strip jumps there */
  showListening(): void {
    const { audition } = this.#app,
      { track } = audition
    for (const row of this.#rows.querySelectorAll('.lis')) {
      row.classList.remove('lis')
      row.querySelector('.seek')?.remove()
      LibraryBrowser.#setButton(row, '▶')
    }
    const index = track ? this.#found.findIndex((m) => m.track === track) : -1
    if (index < 0) return
    const row = this.#rows.children[index],
      bar = document.createElement('i'),
      strip = document.createElement('div')
    strip.className = 'seek'
    strip.title = 'Click to jump'
    strip.append(bar)
    row.append(strip)
    row.classList.add('lis')
    LibraryBrowser.#setButton(row, audition.loading ? '…' : '■')
    const tick = (): void => {
      if (audition.track !== track || !bar.isConnected) return
      bar.style.width = `${(audition.position / (audition.length || 1)) * 100}%`
      requestAnimationFrame(tick)
    }
    tick()
  }

  static #setButton(row: Element, sign: string): void {
    const button = row.querySelector('.pb')
    if (button) button.textContent = sign
  }
  #emptyNote(): string {
    const text = this.#app.library.size
      ? 'No tracks. Widen the BPM range, change the key or press ALL.'
      : 'The library is empty.'
    return `<div class="empty">${text}</div>`
  }
  #reset(): void {
    this.#current = 0
    this.render()
    this.#rows.scrollTop = 0
  }
  #select(index: number): void {
    this.#rows.children.item(this.#current)?.classList.remove('cur')
    this.#current = index
    this.#rows.children.item(index)?.classList.add('cur')
  }
  #listen(index: number): void {
    const track = this.#found.at(index)?.track
    if (!track) return
    this.#select(index)
    if (this.#app.audition.track === track) this.#app.audition.stop()
    else this.#app.listen(track)
  }
  #press(event: MouseEvent): void {
    const row = targetOf(event, '.rw')
    if (!row || event.button) return
    event.preventDefault()
    blurFocused()
    const index = Number(row.dataset.i),
      { track } = this.#found[index],
      strip = targetOf(event, '.seek')
    if (strip) {
      const { left, width } = strip.getBoundingClientRect()
      this.#app.listen(track, clamp((event.clientX - left) / width, 0, 0.99))
      return
    }
    this.#select(index)
    const onCover = !!targetOf(event, '.cv')
    new TrackDrag({ app: this.#app, track, row, press: event, onClick: () => onCover && this.#listen(index) })
  }
}
