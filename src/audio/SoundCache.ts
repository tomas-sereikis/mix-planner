import type { AudioOutput } from '#audio/AudioOutput'
import type { Clip } from '#domain/Clip'
import type { Mix } from '#domain/Mix'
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
  get(mix: Mix, clip: Clip): Promise<AudioBuffer> {
    const key = SoundCache.#key(mix, clip),
      held = this.#sounds.get(key)
    if (held) return held
    const sound = this.#api.audio(clip.track, mix.speedOf(clip)).then((file) => this.#output.decode(file))
    // A failed one can be tried again
    sound.catch(() => this.#sounds.delete(key))
    this.#sounds.set(key, sound)
    return sound
  }
  keepOnly(mix: Mix, clips: readonly Clip[]): void {
    const wanted = new Set(clips.map((clip) => SoundCache.#key(mix, clip)))
    for (const key of this.#sounds.keys()) if (!wanted.has(key)) this.#sounds.delete(key)
  }

  /** The same track at another tempo is another sound */
  static #key(mix: Mix, clip: Clip): string {
    return `${clip.track.file}@${mix.speedOf(clip)}`
  }
}
