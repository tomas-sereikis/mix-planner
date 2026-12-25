import type { AudioOutput } from '#audio/AudioOutput'
import type { Mix } from '#domain/Mix'
import type { PlayableTrack } from '#domain/Track'
import type { Api } from '#services/Api'

/** Decoded tracks at the master tempo. A track takes over 100 MB, so only those near the playhead are kept */
export class SoundCache {
  readonly #api: Api
  readonly #output: AudioOutput
  readonly #sounds = new Map<string, Promise<AudioBuffer>>()

  constructor(api: Api, output: AudioOutput) {
    this.#api = api
    this.#output = output
  }

  get size(): number {
    return this.#sounds.size
  }
  get(mix: Mix, track: PlayableTrack): Promise<AudioBuffer> {
    const key = SoundCache.#key(mix, track),
      held = this.#sounds.get(key)
    if (held) return held
    const sound = this.#api.audio(track, mix.rate(track)).then((file) => this.#output.decode(file))
    // A failed one can be tried again
    sound.catch(() => this.#sounds.delete(key))
    this.#sounds.set(key, sound)
    return sound
  }
  keepOnly(mix: Mix, tracks: readonly PlayableTrack[]): void {
    const wanted = new Set(tracks.map((track) => SoundCache.#key(mix, track)))
    for (const key of this.#sounds.keys()) if (!wanted.has(key)) this.#sounds.delete(key)
  }

  /** The same track at another tempo is another sound */
  static #key(mix: Mix, track: PlayableTrack): string {
    return `${track.file}@${mix.rate(track)}`
  }
}
