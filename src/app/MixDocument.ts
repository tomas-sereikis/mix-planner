import type { TrackLibrary } from '#app/TrackLibrary'
import { Mix } from '#domain/Mix'
import type { SavedClip, SavedMix } from '#domain/SavedMix'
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

/** The open mix as a file: its name, undo and saving */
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
  #undo: string[] = []
  #redo: string[] = []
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
  commit(): void {
    const now = this.#snapshot()
    if (now === this.#current) return
    this.#undo.push(this.#current)
    if (this.#undo.length > UNDO_STEPS) this.#undo.shift()
    this.#redo = []
    this.#current = now
    this.#saveSoon()
  }
  /** false: nothing to undo */
  undo(): boolean {
    return this.#step(this.#undo, this.#redo)
  }
  redo(): boolean {
    return this.#step(this.#redo, this.#undo)
  }

  async open(id: string): Promise<void> {
    await this.flush()
    const saved = await this.#api.mix(id)
    this.#restore(saved)
    this.#id = id
    this.#preferences.mix = id
    this.#forgetHistory()
  }
  async createNew(): Promise<void> {
    await this.flush()
    this.#mix = new Mix()
    this.#missing = []
    this.#maybe = new Set()
    this.#id = null
    this.#name = UNTITLED
    this.#forgetHistory()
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
  #step(from: string[], to: string[]): boolean {
    const snapshot = from.pop()
    if (snapshot === undefined) return false
    to.push(this.#current)
    this.#current = snapshot
    // Undo steps do not carry the missing clips: those stay as they are
    const missing = this.#missing
    this.#restore(JSON.parse(snapshot) as Snapshot)
    this.#missing = missing
    this.#saveSoon()
    return true
  }
  #restore(saved: Snapshot): void {
    const { mix, missing } = Mix.load(saved, (file) => this.#library.find(file))
    this.#mix = mix
    this.#missing = missing
    this.#maybe = new Set(saved.maybe)
    this.name = saved.name
  }
  #forgetHistory(): void {
    this.#undo = []
    this.#redo = []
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
    const saved = this.#saving
      .then(() => this.#api.saveMix(file))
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
