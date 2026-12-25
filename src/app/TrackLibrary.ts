import type { Track } from '#domain/Track'
import type { Api, LibraryReply } from '#services/Api'

/** Low, mid and high of a track, a byte 0..99 per frame */
export interface Waveform {
  readonly fps: number
  readonly bands: readonly Uint8Array[]
}
const decode = (base64: string): Uint8Array => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))

/** The music on this computer and what the analysis found out about it */
export class TrackLibrary {
  readonly #api: Api
  #tracks = new Map<string, Track>()
  /** null: being analysed */
  readonly #waveforms = new Map<string, Waveform | null>()

  #measuring = false
  /** Whole tracks at a glance */
  readonly #overviews = new Map<string, Waveform>()

  constructor(api: Api) {
    this.#api = api
  }

  /** The tempo or key of some tracks is being worked out */
  get measuring(): boolean {
    return this.#measuring
  }
  get size(): number {
    return this.#tracks.size
  }
  get tracks(): Track[] {
    return [...this.#tracks.values()]
  }
  find(file: string): Track | undefined {
    return this.#tracks.get(file)
  }
  waveform(track: Track): Waveform | null {
    return this.#waveforms.get(track.file) ?? null
  }

  overview(track: Track): Waveform | undefined {
    return this.#overviews.get(track.file)
  }
  /** `readyOnly`: only if it was made before; otherwise it takes about half a second */
  async loadOverview(track: Track, readyOnly: boolean): Promise<void> {
    const wave = await this.#api.overview(track, readyOnly)
    if (!wave) return
    const bands = wave.map(decode)
    this.#overviews.set(track.file, { fps: bands[0].length / track.len, bands })
  }

  async load(): Promise<LibraryReply> {
    const reply = await this.#api.library()
    this.#measuring = reply.measuring
    this.#tracks = new Map(reply.tracks.map((track) => [track.file, this.#merge(track)]))
    return reply
  }
  /** Takes over the tempos and keys worked out since the last time; how many */
  async takeMeasured(): Promise<number> {
    const { tracks, busy } = await this.#api.measured()
    this.#measuring = busy
    let count = 0
    for (const { file, bpm, key } of tracks) {
      const track = this.#tracks.get(file)
      if (!track || track.measured) continue
      Object.assign(track, { bpm: track.bpm ?? bpm, key: track.key || key, measured: true })
      count++
    }
    return count
  }
  /** Clips point to the track objects, so a known one is updated instead of replaced */
  #merge(track: Track): Track {
    const known = this.#tracks.get(track.file)
    if (!known) return track
    const { stars, plays, key, hidden, measured } = track
    return Object.assign(known, this.waveform(known) ? { stars, plays, key, hidden, measured } : track)
  }

  /** Works out the grid and waveform. false: that is done or going on already */
  async analyse(track: Track): Promise<boolean> {
    if (this.#waveforms.has(track.file)) return false
    this.#waveforms.set(track.file, null)
    try {
      const { wave, fps, ...found } = await this.#api.analysis(track)
      Object.assign(track, found)
      this.#waveforms.set(track.file, { fps, bands: wave.map(decode) })
    } catch (error) {
      this.#waveforms.delete(track.file)
      track.failed = (error as Error).message
      throw error
    }
    return true
  }
}
