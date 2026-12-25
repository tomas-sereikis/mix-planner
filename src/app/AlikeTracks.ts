import type { Track } from '#domain/Track'
import type { Alike, Api } from '#services/Api'

interface AlikeEvents {
  onChange: () => void
  onError: (error: Error) => void
}
/** ms between two looks at how far the measuring of the library is: soon at first, later the list should stay calm */
const SOON = 2500,
  LATER = 12_000,
  ENOUGH = 200

/** The tracks that sound like a chosen one. The first time they turn up little by little, as the library is measured */
export class AlikeTracks {
  readonly #api: Api
  readonly #events: AlikeEvents
  #track: Track | null = null
  #known = new Map<string, Alike>()
  #total = 0
  #busy = false
  #timer: ReturnType<typeof setTimeout> | undefined

  constructor(api: Api, events: AlikeEvents) {
    this.#api = api
    this.#events = events
  }

  /** The one looked for; null: the list is the usual one */
  get track(): Track | null {
    return this.#track
  }
  get measured(): number {
    return this.#known.size + 1
  }
  get total(): number {
    return this.#total
  }
  get busy(): boolean {
    return this.#busy
  }
  of(track: Track): Alike | undefined {
    return this.#track ? this.#known.get(track.file) : undefined
  }

  find(track: Track): void {
    this.#track = track
    this.#known.clear()
    this.#busy = true
    this.#events.onChange()
    void this.#ask(track)
  }
  stop(): void {
    clearTimeout(this.#timer)
    this.#track = null
    this.#events.onChange()
  }

  async #ask(track: Track): Promise<void> {
    clearTimeout(this.#timer)
    try {
      const { alike, total, busy } = await this.#api.similar(track)
      if (this.#track !== track) return
      this.#known = new Map(alike.map((a) => [a.file, a]))
      this.#total = total
      this.#busy = busy
      this.#events.onChange()
      if (busy) this.#timer = setTimeout(() => void this.#ask(track), alike.length < ENOUGH ? SOON : LATER)
    } catch (error) {
      if (this.#track !== track) return
      this.stop()
      this.#events.onError(error as Error)
    }
  }
}
