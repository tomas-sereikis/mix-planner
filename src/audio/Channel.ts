import type { Mix } from '#domain/Mix'

/** Seconds between two points of an automation curve */
const STEP = 0.02

/** The EQ knob as decibels: 1 is untouched, 0 is out */
export const decibels = (gain: number): number => (gain >= 0.99 ? 0 : Math.max(-40, 40 * (gain - 1)))

export interface ChannelOptions {
  context: BaseAudioContext
  mix: Mix
  /** Of the clip */
  index: number
  buffer: AudioBuffer
  output: AudioNode
}

/** One clip being played: source, three-band EQ and volume, moved by curves drawn ahead of time */
export class Channel {
  readonly source: AudioBufferSourceNode
  /** Low, mid, high, volume */
  readonly controls: readonly AudioParam[]
  readonly #mix: Mix
  readonly #index: number
  readonly #volume: GainNode

  constructor({ context, mix, index, buffer, output }: ChannelOptions) {
    const filter = (type: BiquadFilterType, hertz: number): BiquadFilterNode => {
      const node = context.createBiquadFilter()
      node.type = type
      node.frequency.value = hertz
      return node
    }
    this.#mix = mix
    this.#index = index
    this.source = context.createBufferSource()
    this.source.buffer = buffer
    this.#volume = context.createGain()
    this.#volume.gain.value = 0
    const low = filter('lowshelf', 180),
      mid = filter('peaking', 1000),
      high = filter('highshelf', 3000)
    mid.Q.value = 0.7
    this.source.connect(low).connect(mid).connect(high).connect(this.#volume).connect(output)
    this.controls = [low.gain, mid.gain, high.gain, this.#volume.gain]
  }

  /** Plays from mix second `from`, starting at context time `at`. The buffer is already at the master tempo */
  start(at: number, from: number): void {
    const clip = this.#mix.clips[this.#index]
    this.source.start(at, clip.in / this.#mix.rate(clip.track) + from - clip.start, clip.end - from)
    this.#automate(at, from)
  }
  /** The EQ changed while playing: draws the curves anew without interrupting the sound */
  redraw(at: number, from: number): void {
    for (const control of this.controls) control.cancelScheduledValues(0)
    this.#automate(at, from)
  }
  stop(): void {
    try {
      this.source.stop()
    } catch {
      /* not started yet */
    }
    this.#volume.disconnect()
  }

  #automate(at: number, from: number): void {
    const { end } = this.#mix.clips[this.#index],
      duration = end - from
    if (duration < STEP * 2) return
    const points = Math.ceil(duration / STEP) + 1,
      curves = this.controls.map(() => new Float32Array(points))
    for (let i = 0; i < points; i++) {
      const gains = this.#mix.gains(this.#index, Math.min(end, from + (i / (points - 1)) * duration))
      for (let band = 0; band < 3; band++) curves[band][i] = decibels(gains[band])
      curves[3][i] = gains[3]
    }
    curves[3][points - 1] = 0
    for (const [k, control] of this.controls.entries()) control.setValueCurveAtTime(curves[k], at, duration)
  }
}
