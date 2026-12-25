import type { AudioOutput } from '#audio/AudioOutput'
import type { SoundEvents } from '#audio/Player'
import type { Track } from '#domain/Track'
import type { Api } from '#services/Api'

/** A third in, a club track is usually past its intro */
const DEFAULT_PLACE = 0.33

/** Quick listening to one library track, outside the mix */
export class Audition {
  readonly #api: Api
  readonly #output: AudioOutput
  readonly #events: SoundEvents
  #track: Track | null = null
  #loading = false
  #source: AudioBufferSourceNode | null = null
  #buffer: AudioBuffer | null = null
  #attempt = 0
  #startedAt = 0
  #from = 0

  constructor(api: Api, output: AudioOutput, events: SoundEvents) {
    this.#api = api
    this.#output = output
    this.#events = events
  }

  get track(): Track | null {
    return this.#track
  }
  get loading(): boolean {
    return this.#loading
  }
  get playing(): boolean {
    return !!this.#source
  }
  /** Seconds into the track */
  get position(): number {
    return this.#source ? Math.max(0, this.#from + this.#output.now - this.#startedAt) : 0
  }
  get length(): number {
    return this.#buffer?.duration ?? this.#track?.len ?? 0
  }

  /** `place`: 0..1 of the track */
  async play(track: Track, place = DEFAULT_PLACE): Promise<void> {
    const held = this.#track === track ? this.#buffer : null,
      attempt = ++this.#attempt
    this.#silence()
    this.#track = track
    this.#buffer = held
    this.#loading = !held
    this.#events.onState()
    try {
      await this.#output.hold(this)
      const buffer = held ?? (await this.#output.decode(await this.#api.audio(track)))
      if (attempt !== this.#attempt) return
      this.#buffer = buffer
      this.#loading = false
      this.#start(buffer, place * buffer.duration)
      this.#events.onState()
    } catch (error) {
      if (attempt !== this.#attempt) return
      this.stop()
      this.#events.onError(error as Error)
    }
  }
  stop(): void {
    if (!this.#track) return
    this.#attempt++
    this.#silence()
    this.#track = null
    this.#buffer = null
    this.#loading = false
    this.#output.release(this)
    this.#events.onState()
  }

  #start(buffer: AudioBuffer, from: number): void {
    const source = this.#output.context.createBufferSource()
    source.buffer = buffer
    source.connect(this.#output.input)
    this.#from = from
    this.#startedAt = this.#output.now + 0.02
    source.start(this.#startedAt, from)
    source.onended = () => {
      if (this.#source === source) this.stop()
    }
    this.#source = source
  }
  #silence(): void {
    const source = this.#source
    this.#source = null
    source?.stop()
    source?.disconnect()
  }
}
