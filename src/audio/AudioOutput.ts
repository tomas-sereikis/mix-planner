/** The sound card: one context with a limiter in front of it, opened when first needed */
export class AudioOutput {
  #context: AudioContext | null = null
  #limiter: AudioNode | null = null

  get context(): AudioContext {
    this.#context ??= new AudioContext({ latencyHint: 'playback' })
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
  async wake(): Promise<void> {
    await this.context.resume()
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
