/** Milliseconds from the last sound to the rest */
const REST_AFTER = 1000

/**
 * The sound card: one context with a limiter in front of it, opened when first needed.
 * It rests while nobody plays: macOS holds back a window left alone, and in WebKit a context that was
 * running for over 2 seconds of that stays silent for good, though its clock goes on.
 */
export class AudioOutput {
  #context: AudioContext | null = null
  #limiter: AudioNode | null = null
  readonly #players = new Set<object>()
  #rest: ReturnType<typeof setTimeout> | undefined

  get context(): AudioContext {
    if (!this.#context) {
      this.#context = new AudioContext({ latencyHint: 'playback' })
      // Opened only to decode a track
      if (!this.#players.size) void this.#context.suspend()
    }
    return this.#context
  }
  /** Where every sound goes */
  get input(): AudioNode {
    this.#limiter ??= this.#createLimiter()
    return this.#limiter
  }
  get now(): number {
    return this.context.currentTime
  }
  /** Runs from now until this player lets go */
  async hold(player: object): Promise<void> {
    clearTimeout(this.#rest)
    this.#players.add(player)
    await this.context.resume()
  }
  release(player: object): void {
    if (!this.#players.delete(player) || this.#players.size) return
    this.#rest = setTimeout(() => void this.context.suspend(), REST_AFTER)
  }
  /** For tests: everything runs as usual, but nothing is heard */
  mute(): void {
    const silence = this.context.createGain()
    silence.gain.value = 0
    this.input.disconnect()
    this.input.connect(silence).connect(this.context.destination)
  }
  decode(file: ArrayBuffer): Promise<AudioBuffer> {
    return this.context.decodeAudioData(file)
  }

  #createLimiter(): AudioNode {
    const limiter = this.context.createDynamicsCompressor()
    limiter.threshold.value = -2
    limiter.knee.value = 0
    limiter.ratio.value = 20
    limiter.attack.value = 0.002
    limiter.release.value = 0.1
    limiter.connect(this.context.destination)
    return limiter
  }
}
