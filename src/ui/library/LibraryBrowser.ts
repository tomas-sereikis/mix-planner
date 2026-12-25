import type { App } from '#app/App'
import type { Clip } from '#domain/Clip'
import { clamp } from '#domain/math'
import type { Track } from '#domain/Track'
import { type Match, type SortBy, TrackSearch } from '#domain/TrackSearch'
import type { MixView } from '#services/MixView'
import { blurFocused, byId, dropBrokenImages, plural, targetOf } from '#ui/dom'
import { LibraryFilters } from '#ui/library/LibraryFilters'
import { RowWaves } from '#ui/library/RowWaves'
import { TrackDrag } from '#ui/library/TrackDrag'
import { TrackMenu } from '#ui/library/TrackMenu'
import { TrackRow } from '#ui/library/TrackRow'

/** Rows shown at once; the rest is found by searching */
const MOST = 400

/** The library list: what fits after the last track, quick listening, and dragging into the mix */
export class LibraryBrowser {
  readonly #app: App
  readonly #filters: LibraryFilters
  readonly #row: TrackRow
  readonly #waves: RowWaves
  readonly #menu: TrackMenu
  readonly #rows = byId('rows')
  readonly #headings = byId('cols')
  readonly #count = byId('count')
  readonly #alike = byId('alike')
  /** The clip whose track the list fits */
  #after: Clip | undefined
  #found: Match[] = []
  #current = 0
  #sort: SortBy = 'match'

  constructor(app: App) {
    this.#app = app
    this.#filters = new LibraryFilters(app, () => this.#reset())
    this.#row = new TrackRow(app.api)
    this.#waves = new RowWaves(app, this.#rows, (row) => this.#found.at(Number(row.dataset.i))?.track)
    this.#alike.onclick = () => app.alike.stop()
    byId('reload').onclick = () => void app.reloadLibrary()
    this.#headings.onclick = (e) => {
      const column = targetOf(e, '[data-k]')?.dataset.k as SortBy | undefined
      if (!column) return
      // A second click goes back to the best match first
      this.#sort = this.#sort === column ? 'match' : column
      this.#reset()
    }
    this.#rows.onmousedown = (e) => this.#press(e)
    this.#menu = new TrackMenu(app)
    this.#rows.oncontextmenu = (e) => {
      const row = targetOf(e, '.rw')
      e.preventDefault()
      if (!row) return
      const index = Number(row.dataset.i)
      this.#select(index)
      this.#menu.open(this.#found[index].track, e)
    }
    this.#rows.ondblclick = (e) => {
      if (targetOf(e, '.rw') && !targetOf(e, '.cv,.wv,.no,.st,.kc,.hide')) this.addCurrent()
    }
  }

  /** Index of the highlighted row */
  get current(): number {
    return this.#current
  }
  get state(): Pick<MixView, 'sort' | 'filters'> {
    return { sort: this.#sort, filters: this.#filters.state }
  }
  /** The list as it was left; the playhead has to be in its place already */
  set state({ sort, filters }: Pick<MixView, 'sort' | 'filters'>) {
    this.followMix()
    this.#sort = sort
    this.#filters.state = filters
    this.#reset()
  }
  libraryChanged(): void {
    this.#filters.setTracks(this.#app.library.tracks)
  }
  /** Offers what fits after the track at the playhead, or after the last one */
  followMix(): void {
    this.#after = this.#app.goesAfter
    this.#filters.match(this.#after?.track)
    // With one's own filters the list stays where it is
    if (this.#app.preferences.offerAfter !== 'own') this.#current = 0
  }
  /** The playhead moved: a new list when it came to another track */
  followPlayhead(): void {
    if (this.#app.goesAfter === this.#after) return
    this.#after = this.#app.goesAfter
    if (this.#app.preferences.offerAfter === 'own') return
    this.#filters.match(this.#after?.track, true)
    this.#reset()
  }
  closeMenu(): void {
    this.#menu.close()
  }
  showKey(key: string): void {
    this.#filters.chooseKey(key)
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
  /** Marks the highlighted track as maybe going into this mix, or takes the mark off */
  toggleMaybe(): void {
    const match = this.#found.at(this.#current)
    if (match) this.#app.toggleMaybe(match.track)
  }
  /** Looks for tracks that sound like the highlighted one */
  findAlike(): void {
    const match = this.#found.at(this.#current)
    if (match) this.#app.findAlike(match.track)
  }
  addCurrent(): void {
    const match = this.#found.at(this.#current)
    if (!match) return
    this.#app.audition.stop()
    this.#app.addNext(match.track)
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
    const { document: file, alike } = this.#app
    this.#showAlike()
    this.#rows.innerHTML =
      this.#found
        .map((match, i) =>
          this.#row.html(match, i, {
            current: i === this.#current,
            maybe: file.isMaybe(match.track),
            alike: alike.of(match.track),
          })
        )
        .join('') || this.#emptyNote()
    dropBrokenImages(this.#rows)
    this.#waves.watch(this.#rows.querySelectorAll('.rw'))
    this.showListening()
  }
  /** Marks the row being listened to and shows how far it is */
  showListening(): void {
    const { audition } = this.#app,
      { track } = audition
    for (const row of this.#rows.querySelectorAll('.lis')) {
      row.classList.remove('lis')
      LibraryBrowser.#setButton(row, '▶')
    }
    const index = track ? this.#found.findIndex((m) => m.track === track) : -1
    if (index < 0) return
    const row = this.#rows.children[index],
      place = row.querySelector<HTMLElement>('.wv i')
    row.classList.add('lis')
    LibraryBrowser.#setButton(row, audition.loading ? '…' : '■')
    const tick = (): void => {
      if (audition.track !== track || !place?.isConnected) return
      place.style.left = `${(audition.position / (audition.length || 1)) * 100}%`
      requestAnimationFrame(tick)
    }
    tick()
  }

  /** What the list is compared with; pressing it goes back to the usual list */
  #showAlike(): void {
    const { track, measured, total, busy } = this.#app.alike
    this.#alike.hidden = !track
    if (!track) return
    this.#alike.textContent = `≈ ${track.title}  ×`
    this.#alike.title = `Tracks in any key that sound like ${track.title}; choose a key to narrow them. Press to see the usual list again`
    if (busy) this.#count.textContent += ` · listening to the library ${measured} / ${total}`
  }
  static #setButton(row: Element, sign: string): void {
    const button = row.querySelector('.pb')
    if (button) button.textContent = sign
  }
  #emptyNote(): string {
    if (this.#filters.only === 'maybe')
      return '<div class="empty">Nothing is marked for this mix yet: press ⚑ on a track, or N.</div>'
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
  /** A press on a star, the key or the × of a row */
  #mark(event: MouseEvent, track: Track): boolean {
    const star = targetOf(event, '[data-star]')?.dataset.star,
      key = targetOf(event, '[data-key]')?.dataset.key
    // Once more on the same star takes the rating off
    if (star) this.#app.rate(track, track.stars === Number(star) ? 0 : Number(star))
    else if (key) this.#filters.chooseKey(key)
    else if (targetOf(event, '.hide')) this.#app.hide(track, !track.hidden)
    else return false
    return true
  }
  #press(event: MouseEvent): void {
    const row = targetOf(event, '.rw')
    // Ctrl + press is the right button on a Mac
    if (!row || event.button || event.ctrlKey) return
    event.preventDefault()
    blurFocused()
    const index = Number(row.dataset.i),
      { track } = this.#found[index],
      strip = targetOf(event, '.wv')
    if (strip) {
      const { left, width } = strip.getBoundingClientRect()
      this.#select(index)
      this.#app.listen(track, clamp((event.clientX - left) / width, 0, 0.99))
      return
    }
    this.#select(index)
    if (targetOf(event, '.no')) {
      this.toggleMaybe()
      return
    }
    if (this.#mark(event, track)) return
    const onCover = !!targetOf(event, '.cv')
    new TrackDrag({ app: this.#app, track, row, press: event, onClick: () => onCover && this.#listen(index) })
  }
}
