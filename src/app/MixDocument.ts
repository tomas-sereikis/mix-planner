import type { TrackLibrary } from '#app/TrackLibrary'
import { Mix } from '#domain/Mix'
import type { GridState, History, HistoryStep, SavedClip, SavedMix } from '#domain/SavedMix'
import type { Track } from '#domain/Track'
import type { Api } from '#services/Api'
import type { Preferences } from '#services/Preferences'

const UNTITLED = 'New mix'
const UNDO_STEPS = 200
const SAVE_DELAY = 300

interface MixDocumentOptions {
  api: Api
  library: TrackLibrary
  preferences: Preferences
  onError: (error: Error) => void
}
type Snapshot = SavedMix & { name: string }

/** The open mix as a file: its name, saving, and undo that is kept with it */
export class MixDocument {
  readonly #api: Api
  readonly #library: TrackLibrary
  readonly #preferences: Preferences
  readonly #onError: (error: Error) => void
  #mix = new Mix()
  #id: string | null = null
  #name = UNTITLED
  /** Clips whose file is gone: kept in the saved mix, not shown */
  #missing: readonly SavedClip[] = []
  /** Files marked as maybe going into this mix */
  #maybe: ReadonlySet<string> = new Set()
  #undo: HistoryStep[] = []
  #redo: HistoryStep[] = []
  #current = this.#snapshot()
  #saveTimer: ReturnType<typeof setTimeout> | undefined
  #saving: Promise<unknown> = Promise.resolve()

  constructor({ api, library, preferences, onError }: MixDocumentOptions) {
    this.#api = api
    this.#library = library
    this.#preferences = preferences
    this.#onError = onError
    addEventListener('pagehide', () => void this.flush())
    addEventListener('blur', () => void this.flush())
  }

  get mix(): Mix {
    return this.#mix
  }
  get id(): string | null {
    return this.#id
  }
  get name(): string {
    return this.#name
  }
  set name(name: string) {
    this.#name = name.trim() || UNTITLED
  }
  /** Nobody has named it yet */
  get untitled(): boolean {
    return this.#name === UNTITLED
  }
  get missing(): readonly SavedClip[] {
    return this.#missing
  }

  isMaybe(track: Track): boolean {
    return this.#maybe.has(track.file)
  }
  toggleMaybe({ file }: Track): void {
    const others = [...this.#maybe].filter((f) => f !== file)
    this.#maybe = new Set(this.#maybe.has(file) ? others : [...others, file])
  }

  /** Call after every finished edit: makes an undo step and saves, if anything changed */
  commit(grid?: HistoryStep['grid']): void {
    const now = this.#snapshot()
    if (now === this.#current && !grid) return
    this.#undo.push(grid ? { mix: this.#current, grid } : { mix: this.#current })
    if (this.#undo.length > UNDO_STEPS) this.#undo.shift()
    this.#redo = []
    this.#current = now
    this.#saveSoon()
  }
  get canUndo(): boolean {
    return this.#undo.length > 0
  }
  get canRedo(): boolean {
    return this.#redo.length > 0
  }
  /** false: nothing to undo */
  undo(): boolean {
    return this.#step(this.#undo, this.#redo, 'before')
  }
  redo(): boolean {
    return this.#step(this.#redo, this.#undo, 'after')
  }

  async open(id: string): Promise<void> {
    await this.flush()
    const [saved, history] = await Promise.all([this.#api.mix(id), this.#api.history(id)])
    this.#restore(saved)
    this.#id = id
    this.#preferences.mix = id
    this.#startHistory(history)
  }
  async createNew(): Promise<void> {
    await this.flush()
    this.#mix = new Mix()
    this.#missing = []
    this.#maybe = new Set()
    this.#id = null
    this.#name = UNTITLED
    this.#startHistory(null)
  }
  async duplicate(): Promise<void> {
    await this.flush()
    this.#id = null
    this.#name += ' copy'
    this.#current = this.#snapshot()
    await this.#save()
  }
  /** The backend keeps a copy among the deleted ones */
  async delete(): Promise<void> {
    await this.flush()
    if (this.#id) await this.#api.deleteMix(this.#id)
    await this.createNew()
  }
  /** Finishes any saving that is waiting or going on */
  async flush(): Promise<void> {
    await (this.#saveTimer === undefined ? this.#saving : this.#save())
  }

  /** Writes the file now. false: it could not be written, onError was told why */
  save(): Promise<boolean> {
    return this.#save()
  }

  #snapshot(): string {
    return JSON.stringify({ name: this.#name, maybe: [...this.#maybe], ...this.#mix.toJSON() })
  }
  #step(from: HistoryStep[], to: HistoryStep[], side: 'before' | 'after'): boolean {
    const step = from.pop()
    if (!step) return false
    to.push({ ...step, mix: this.#current })
    this.#current = step.mix
    // Before the mix: untrimmed clips take their ends from the grid
    if (step.grid) this.#setGrid(step.grid.file, step.grid[side])
    // Steps do not carry the missing clips: those stay as they are
    const missing = this.#missing
    this.#restore(JSON.parse(step.mix) as Snapshot)
    this.#missing = missing
    this.#saveSoon()
    return true
  }
  #setGrid(file: string, state: GridState): void {
    const track = this.#library.find(file)
    if (!track) return
    // A field that is not there in the saved step was not set then
    Object.assign(track, { phrases: undefined, confidence: undefined, corrected: undefined }, state)
    this.#api.saveGrid(track).catch(this.#onError)
  }
  #restore(saved: Snapshot): void {
    const { mix, missing } = Mix.load(saved, (file) => this.#library.find(file))
    this.#mix = mix
    this.#missing = missing
    this.#maybe = new Set(saved.maybe)
    this.name = saved.name
  }
  #startHistory(history: History | null): void {
    this.#undo = history?.undo ?? []
    this.#redo = history?.redo ?? []
    this.#current = this.#snapshot()
  }
  #saveSoon(): void {
    clearTimeout(this.#saveTimer)
    this.#saveTimer = setTimeout(() => void this.#save(), SAVE_DELAY)
  }
  #save(): Promise<boolean> {
    clearTimeout(this.#saveTimer)
    this.#saveTimer = undefined
    this.#id ??= `mix-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`
    this.#preferences.mix = this.#id
    const { tempo, clips } = this.#mix.toJSON(),
      file = { id: this.#id, name: this.#name, tempo, clips: [...clips, ...this.#missing], maybe: [...this.#maybe] }
    const history = { undo: [...this.#undo], redo: [...this.#redo] }
    const saved = this.#saving
      .then(() => this.#api.saveMix(file))
      .then(() => this.#api.saveHistory(file.id, history))
      .then(
        () => true,
        (error: Error) => {
          this.#onError(error)
          return false
        }
      )
    this.#saving = saved
    return saved
  }
}
