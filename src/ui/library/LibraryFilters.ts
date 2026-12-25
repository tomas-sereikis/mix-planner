import type { App } from '#app/App'
import { isKeyChoice, KEY_CHOICES, type KeyMode, KeyRelation, parseKey, relate } from '#domain/keys'
import type { Track } from '#domain/Track'
import type { TrackCriteria } from '#domain/TrackSearch'
import type { FilterState, SpecialList } from '#services/MixView'
import type { OfferAfter } from '#services/Preferences'
import { Dropdown } from '#ui/Dropdown'
import { byId, targetOf } from '#ui/dom'
import { KEY_TONES } from '#ui/keyTones'

const DAY = 86_400
/** ± %, null: any tempo */
const TOLERANCES = [3, 6, 10, null]

/** The panel beside the list: key, tempo, year, date added, folder; and the search box above it */
export class LibraryFilters {
  readonly #app: App
  readonly #onChange: () => void
  readonly #search = byId<HTMLInputElement>('q')
  readonly #anyKey = byId('allk')
  readonly #keys = byId('keys')
  readonly #keyChoices = byId('keychoice')
  readonly #tempoRange = byId('bpmv')
  readonly #tolerances = byId('tol')
  readonly #after = new Dropdown(byId<HTMLSelectElement>('after'))
  readonly #year = this.#dropdown('yr')
  readonly #added = this.#dropdown('ad')
  readonly #folder = this.#dropdown('st')
  readonly #maybe = byId('maybe')
  readonly #hidden = byId('hidden')
  #only: SpecialList | null = null
  /** Every key and tempo */
  #all = true
  #keyNumber = 1
  #keyMode: KeyMode = 'm'
  #tolerance: number | null = 6
  /** The track whose likes were narrowed to a key by hand */
  #keyedFor: Track | null = null

  constructor(app: App, onChange: () => void) {
    this.#app = app
    this.#onChange = onChange
    this.#keyChoices.onclick = (e) => {
      const choice = targetOf(e, '[data-choice]')?.dataset.choice ?? null
      if (isKeyChoice(choice)) {
        this.#useKey()
        this.#set(() => (app.preferences.keyChoice = choice))
      }
    }
    this.#search.oninput = onChange
    const special = (list: SpecialList) => () => {
      this.#only = this.#only === list ? null : list
      onChange()
    }
    this.#maybe.onclick = special('maybe')
    this.#hidden.onclick = special('hidden')
    const after = byId<HTMLSelectElement>('after')
    after.value = app.preferences.offerAfter
    this.#after.refresh()
    after.onchange = () => {
      app.preferences.offerAfter = this.#after.value as OfferAfter
      app.browser.followMix()
      onChange()
    }
    this.#anyKey.onclick = () => this.#choose(() => (this.#all = !this.#all), this.#all)
    this.#keys.onclick = (e) => {
      const key = targetOf(e, '[data-k]')?.dataset.k
      if (key) this.chooseKey(key)
    }
    this.#tolerances.onclick = (e) => {
      const percent = targetOf(e, '[data-t]')?.dataset.t
      if (percent) this.#set(() => (this.#tolerance = percent === 'any' ? null : Number(percent)))
    }
  }

  get only(): SpecialList | null {
    return this.#only
  }
  get criteria(): TrackCriteria {
    const days = Number(this.#added.value),
      { alike } = this.#app
    return {
      key: this.#all ? null : this.#key,
      anyKey: this.#anyKeyDoes,
      keyChoice: this.#app.preferences.keyChoice,
      bpm: this.#bpm,
      tolerance: this.#all ? null : this.#tolerance,
      text: this.#search.value,
      year: Number(this.#year.value),
      since: days ? Date.now() / 1000 - days * DAY : 0,
      folders: this.#folder.values,
      used: this.#used,
      ...(alike.track ? { alike: (track: Track) => alike.of(track)?.distance } : {}),
      ...(this.#only ? { only: this.#isIn(this.#only) } : {}),
    }
  }
  get state(): FilterState {
    return {
      all: this.#all,
      keyNumber: this.#keyNumber,
      keyMode: this.#keyMode,
      tolerance: this.#tolerance,
      only: this.#only,
      text: this.#search.value,
      year: this.#year.value,
      added: this.#added.value,
      folders: this.#folder.values,
    }
  }
  set state(state: FilterState) {
    this.#all = state.all
    this.#keyNumber = state.keyNumber
    this.#keyMode = state.keyMode
    this.#tolerance = state.tolerance
    this.#only = state.only ?? null
    this.#search.value = state.text
    this.#year.value = state.year
    this.#added.value = state.added
    this.#folder.values = state.folders ?? []
  }
  /** Points at what fits after a track. `keepAll`: only if the user is not looking at everything */
  match(track: Track | undefined, keepAll = false): void {
    if (this.#app.preferences.offerAfter === 'own') return
    if (!keepAll) this.#all = !track
    if (track?.key) [this.#keyNumber, this.#keyMode] = parseKey(track.key)
  }
  /** A text search looks past the key, so it is cleared */
  chooseKey(key: string): void {
    this.#search.value = ''
    this.#useKey()
    this.#choose(() => ([this.#keyNumber, this.#keyMode] = parseKey(key)))
  }
  stepKey(by: number): void {
    this.#useKey()
    this.#choose(() => (this.#keyNumber = ((this.#keyNumber + by + 11) % 12) + 1))
  }
  toggleKeyMode(): void {
    this.#useKey()
    this.#choose(() => (this.#keyMode = this.#keyMode === 'm' ? 'd' : 'm'))
  }
  clearSearch(): void {
    this.#search.value = ''
    this.#onChange()
  }
  /** The library was read: offers its folders, and years counted from this one */
  setTracks(tracks: readonly Track[]): void {
    const now = new Date().getFullYear(),
      folders = [...new Set(tracks.map((t) => t.folder))].filter(Boolean).sort()
    this.#year.setOptions([
      { value: '0', label: 'All' },
      { value: `${now}`, label: `${now}` },
      { value: `${now - 1}`, label: `${now - 1} and newer` },
      { value: `${now - 5}`, label: `${now - 5} and newer` },
      { value: '-2010', label: 'Classics, up to 2010' },
    ])
    this.#folder.setOptions([{ value: '', label: 'All' }, ...folders.map((f) => ({ value: f, label: f }))])
  }

  render(): void {
    const around = (percent: number): number => Math.round(this.#bpm * (1 + percent / 100))
    const { keyChoice } = this.#app.preferences,
      used = this.#used,
      marked = this.#app.library.tracks.filter((t) => this.#app.document.isMaybe(t) && !used.has(t)).length
    this.#maybe.textContent = marked ? `⚑ MAYBE ${marked}` : '⚑ MAYBE'
    this.#maybe.classList.toggle('on', this.#only === 'maybe')
    const hidden = this.#app.library.tracks.filter((t) => t.hidden).length
    // The list of the last one closes with it
    if (!hidden && this.#only === 'hidden') this.#only = null
    this.#hidden.hidden = !hidden
    this.#hidden.textContent = `HIDDEN ${hidden}`
    this.#hidden.classList.toggle('on', this.#only === 'hidden')
    this.#anyKey.classList.toggle('on', this.#all)
    for (const button of this.#keyChoices.querySelectorAll<HTMLElement>('[data-choice]'))
      button.classList.toggle('on', !this.#all && !this.#anyKeyDoes && button.dataset.choice === keyChoice)
    this.#keys.innerHTML = ['m', 'd']
      .flatMap((mode) => Array.from({ length: 12 }, (_, i) => this.#keyCell(`${i + 1}${mode}`)))
      .join('')
    const tolerance = this.#all ? null : this.#tolerance
    this.#tempoRange.textContent = tolerance === null ? 'any' : `${around(-tolerance)}–${around(tolerance)}`
    this.#tolerances.innerHTML = TOLERANCES.map((percent) => {
      const chosen = !this.#all && percent === this.#tolerance
      return `<button style="flex:1" class="${chosen ? 'on' : ''}" data-t="${percent ?? 'any'}">${percent === null ? 'ANY' : `±${percent}%`}</button>`
    }).join('')
  }

  /** Everything is played at the master tempo of its place, whatever its own is */
  get #bpm(): number {
    const { mix, playback, preferences } = this.#app
    return mix.bpmAt(preferences.offerAfter === 'last' ? mix.total : playback.head)
  }
  /** What sounds alike is looked for in every key, until a key is chosen for it */
  get #anyKeyDoes(): boolean {
    const { track } = this.#app.alike
    return !!track && track !== this.#keyedFor
  }
  #useKey(): void {
    this.#keyedFor = this.#app.alike.track
  }
  #isIn(list: SpecialList): (track: Track) => boolean {
    return (track) => (list === 'hidden' ? track.hidden : !track.hidden && this.#app.document.isMaybe(track))
  }
  get #used(): Set<Track> {
    return new Set(this.#app.mix.clips.map((c) => c.track))
  }
  get #key(): string {
    return `${this.#keyNumber}${this.#keyMode}`
  }
  #keyCell(key: string): string {
    const relation = relate(this.#key, key),
      offered: readonly KeyRelation[] = KEY_CHOICES[this.#app.preferences.keyChoice]
    // The key itself is always shown, also when only others are offered
    if (this.#all || this.#anyKeyDoes || (relation !== KeyRelation.Same && !offered.includes(relation)))
      return `<div class="kb" data-k="${key}">${key}</div>`
    const look = relation === KeyRelation.Same ? 'c' : 'fits'
    return `<div class="kb ${look}" style="--tone:var(--${KEY_TONES[relation]})" data-k="${key}">${key}</div>`
  }
  /** The user's own key, or ALL: it is kept from now on, whatever is added to the mix */
  #choose(change: () => void, all = false): void {
    this.#app.preferences.offerAfter = 'own'
    this.#after.value = 'own'
    this.#set(change, all)
  }
  /** Choosing a key or tempo turns ALL off */
  #set(change: () => void, all = false): void {
    this.#all = all
    this.#only = null
    change()
    this.#onChange()
  }
  #dropdown(id: string): Dropdown {
    const select = byId<HTMLSelectElement>(id)
    select.onchange = () => this.#onChange()
    return new Dropdown(select)
  }
}
