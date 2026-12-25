import type { Clip } from '#domain/Clip'
import type { Mix } from '#domain/Mix'
import type { SpeedCurve } from '#domain/SpeedCurve'

/** Seconds between two points of an automation curve */
const STEP = 0.02
/** Seconds a channel may be off its place and still count as right */
const TOLERANCE = 0.004

/** The EQ knob as decibels: 1 is untouched, 0 is out */
export const decibels = (gain: number): number => (gain >= 0.99 ? 0 : Math.max(-40, 40 * (gain - 1)))

export interface ChannelOptions {
  context: BaseAudioContext
  mix: Mix
  clip: Clip
  /** The track at the master tempo of the mix */
  buffer: AudioBuffer
  output: AudioNode
}

/** One clip being played: source, three-band EQ and volume, moved by curves drawn ahead of time */
export class Channel {
  readonly source: AudioBufferSourceNode
  /** Low, mid, high, volume */
  readonly controls: readonly AudioParam[]
  readonly #volume: GainNode
  /** Of the track in the buffer */
  readonly #speed: SpeedCurve
  #mix: Mix
  #clip: Clip
  /** Context time of the start, and the place in the buffer it began from and will end at */
  #startedAt = 0
  #from = 0
  #to = 0

  constructor({ context, mix, clip, buffer, output }: ChannelOptions) {
    const filter = (type: BiquadFilterType, hertz: number): BiquadFilterNode => {
      const node = context.createBiquadFilter()
      node.type = type
      node.frequency.value = hertz
      return node
    }
    this.#mix = mix
    this.#clip = clip
    this.#speed = mix.speedOf(clip)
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

  get clip(): Clip {
    return this.#clip
  }
  /** Plays from mix second `from`, starting at context time `at` */
  start(at: number, from: number): void {
    this.#startedAt = at
    this.#from = this.#speed.timeOf(this.#mix.toTrack(this.#clip, from))
    this.#to = this.#speed.timeOf(this.#clip.out)
    this.source.start(at, this.#from, this.#to - this.#from)
    this.#automate(at, from)
  }
  soundingAt(now: number): boolean {
    return now >= this.#startedAt && this.#heardAt(now) < this.#to
  }
  /** Mix second of what is heard, as the clip lies now: an edit moves it, the sound itself goes on */
  positionAt(now: number): number {
    return this.#mix.toMix(this.#clip, this.#speed.placeAt(this.#heardAt(now)))
  }
  /** The same clip in the mix as it is after an edit; undo makes new ones */
  attach(mix: Mix, clip: Clip): void {
    this.#mix = mix
    this.#clip = clip
  }
  /** Whether it can simply go on when mix second `position` is heard at `now` */
  isRight(now: number, position: number): boolean {
    return (
      this.soundingAt(now) &&
      position >= this.#clip.start - TOLERANCE &&
      String(this.#speed) === String(this.#mix.speedOf(this.#clip)) &&
      Math.abs(this.positionAt(now) - position) < TOLERANCE &&
      this.#speed.timeOf(this.#clip.out) <= this.#to + TOLERANCE
    )
  }
  /** The EQ or the ends changed: draws the curves anew without interrupting the sound */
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

  /** Second of the buffer */
  #heardAt(now: number): number {
    return this.#from + now - this.#startedAt
  }
  #automate(at: number, from: number): void {
    const { end } = this.#clip,
      index = this.#mix.clips.indexOf(this.#clip),
      began = this.#mix.toClock(from),
      duration = this.#mix.toClock(end) - began
    if (index < 0 || duration < STEP * 2) return
    const points = Math.ceil(duration / STEP) + 1,
      curves = this.controls.map(() => new Float32Array(points))
    for (let i = 0; i < points; i++) {
      const gains = this.#mix.gains(index, Math.min(end, this.#mix.fromClock(began + (i / (points - 1)) * duration)))
      for (let band = 0; band < 3; band++) curves[band][i] = decibels(gains[band])
      curves[3][i] = gains[3]
    }
    curves[3][points - 1] = 0
    for (const [k, control] of this.controls.entries()) control.setValueCurveAtTime(curves[k], at, duration)
  }
}
