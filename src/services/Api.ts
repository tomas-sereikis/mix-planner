import type { Part } from '#audio/Score'
import type { History, MixDocumentFile } from '#domain/SavedMix'
import type { Track } from '#domain/Track'

export interface LibraryReply {
  tracks: Track[]
  /** What is wrong with Traktor's collection, if anything */
  note: string | null
  folder: string
  /** The tempo or key of some is being worked out: ask for `measured` */
  measuring: boolean
  selftest: boolean
}
export interface MeasuredReply {
  /** Those worked out so far */
  tracks: Pick<Track, 'file' | 'bpm' | 'key'>[]
  /** More are under way: ask again */
  busy: boolean
}
export interface Analysis {
  bpm: number
  grid: number
  phrases: number[]
  confidence: number
  corrected?: boolean
  len: number
  /** Frames a second of the waveform */
  fps: number
  /** Low, mid and high, base64, a byte 0..99 per frame */
  wave: [string, string, string]
}
export interface MixSummary {
  id: string
  name: string
  tracks: number
}
/** Another track beside one that is looked for */
export interface Alike {
  file: string
  /** 1 is as far as two tracks usually are */
  distance: number
  /** Kick, bass, groove and colour that are really close */
  close: [kick: boolean, bass: boolean, groove: boolean, color: boolean]
}
export interface AlikeReply {
  /** Of the tracks measured so far, the most alike first */
  alike: Alike[]
  total: number
  /** More are being measured: ask again */
  busy: boolean
}
/** Where to begin: a second of the mix, or 0..1 of a track that is listened to aside */
export type Start = { second: number } | { share: number }
/** What is heard */
export interface SoundReply {
  playing: boolean
  second: number
  total: number
  /** Tracks in the memory */
  held: number
  /** Why a track further on could not be loaded; told once */
  error: string | null
}
type Query = Record<string, string | number>

/** Everything asked from the Rust side */
export class Api {
  /** The app answers on its own mp:// scheme; the QA server answers the same paths under /api */
  readonly #base = '__TAURI_INTERNALS__' in globalThis ? 'mp://localhost' : '/api'

  library(): Promise<LibraryReply> {
    return this.#json('/library')
  }
  analysis(track: Track): Promise<Analysis> {
    return this.#json('/analysis', { f: track.file })
  }
  /** The whole track in 800 steps, coded as in Analysis. null: not made yet, when only a ready one was wanted */
  async overview(track: Track, readyOnly: boolean): Promise<Analysis['wave'] | null> {
    const query = { f: track.file, ...(readyOnly ? { ready: 1 } : {}) },
      reply = await this.#json<Pick<Analysis, 'wave'> | null>('/overview', query)
    return reply?.wave ?? null
  }
  /** Answers once it sounds. `turn`: of two requests the one with the higher number holds */
  play(turn: number, parts: Part[], start: Start): Promise<SoundReply> {
    return this.#sound('play', { turn, parts, start })
  }
  change(turn: number, parts: Part[]): Promise<SoundReply> {
    return this.#sound('change', { turn, parts })
  }
  stop(turn: number): Promise<SoundReply> {
    return this.#sound('stop', { turn })
  }
  warm(turn: number, parts: Part[]): Promise<SoundReply> {
    return this.#sound('warm', { turn, parts })
  }
  sound(): Promise<SoundReply> {
    return this.#sound('state', { turn: 0 })
  }
  coverUrl(track: Track): string {
    return this.#url('/cover', { f: track.file })
  }
  measured(): Promise<MeasuredReply> {
    return this.#json('/measured')
  }
  similar(track: Track): Promise<AlikeReply> {
    return this.#json('/similar', { f: track.file })
  }
  /** Kept by this app; Traktor's collection is not written to */
  async rate({ file, stars }: Track): Promise<void> {
    await this.#call('/mark', {}, { file, stars })
  }
  async hide({ file, hidden }: Track): Promise<void> {
    await this.#call('/mark', {}, { file, hidden })
  }
  /** Keeps the grid of a track that was corrected by hand, or forgets the correction */
  async saveGrid({ file, grid, phrases, corrected }: Track): Promise<void> {
    await this.#call('/grid', {}, corrected ? { file, grid, phrases } : { file, grid: null })
  }
  /** null: none kept yet */
  history(id: string): Promise<History | null> {
    return this.#json('/mix/history', { id })
  }
  async saveHistory(id: string, history: History): Promise<void> {
    await this.#call('/mix/history/save', { id }, history)
  }
  mixes(): Promise<MixSummary[]> {
    return this.#json('/mixes')
  }
  mix(id: string): Promise<MixDocumentFile> {
    return this.#json('/mix', { id })
  }
  async saveMix(mix: MixDocumentFile): Promise<void> {
    await this.#call('/mix/save', {}, mix)
  }
  async deleteMix(id: string): Promise<void> {
    await this.#call('/mix/delete', { id }, null)
  }
  async reportSelfTest(report: object): Promise<void> {
    await this.#call('/selftest', {}, report)
  }

  async #sound(what: string, request: object): Promise<SoundReply> {
    return (await (await this.#call(`/sound/${what}`, {}, request)).json()) as SoundReply
  }
  #url(path: string, query: Query): string {
    // encodeURIComponent leaves ' as it is, which would end an attribute in the page
    const encode = (v: string | number): string => encodeURIComponent(v).replace(/'/g, '%27')
    const pairs = Object.entries(query).map(([k, v]) => `${k}=${encode(v)}`)
    return `${this.#base}${path}?${pairs.join('&')}`
  }
  async #call(path: string, query: Query = {}, body?: object | null): Promise<Response> {
    const reply = await fetch(
      this.#url(path, query),
      body === undefined ? {} : { method: 'POST', body: JSON.stringify(body) }
    )
    if (!reply.ok) throw new Error((await reply.text()) || `Error ${reply.status}`)
    return reply
  }
  async #json<T>(path: string, query?: Query): Promise<T> {
    return (await (await this.#call(path, query)).json()) as T
  }
}
