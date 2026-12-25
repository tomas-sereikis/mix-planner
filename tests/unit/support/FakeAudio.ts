import assert from 'node:assert/strict'

type Curve = { values: Float32Array; at: number; dur: number }

/** Records the automation curves and refuses overlapping ones, as Web Audio does */
const param = () => ({
  value: 0,
  curves: [] as Curve[],
  setValueCurveAtTime(values: Float32Array, at: number, dur: number) {
    for (const c of this.curves) assert.ok(at >= c.at + c.dur - 1e-9 || at + dur <= c.at + 1e-9, 'curves overlap')
    assert.ok(at >= 0 && dur > 0)
    this.curves.push({ values, at, dur })
  },
  cancelScheduledValues() {
    this.curves = []
  },
})
export type FakeParam = ReturnType<typeof param>

const node = () => ({
  gain: param(),
  frequency: param(),
  Q: param(),
  threshold: param(),
  knee: param(),
  ratio: param(),
  attack: param(),
  release: param(),
  playbackRate: { value: 1 },
  started: [] as number[],
  stopped: false,
  connect: <T>(next: T): T => next,
  disconnect: () => undefined,
  start(...times: number[]) {
    this.started = times
  },
  stop() {
    this.stopped = true
  },
})

/** Web Audio and the backend, without either: the test moves the clock and sees what was asked for */
export class FakeAudio {
  static readonly LENGTH = 200
  readonly sources: ReturnType<typeof node>[] = []
  /** Files asked for, and at which tempo */
  readonly requests: { file: string; rate: number }[] = []
  broken = false
  now = 0
  running = true

  install(): void {
    Object.assign(globalThis, {
      AudioContext: this.contextClass(),
      fetch: (url: string) => Promise.resolve(this.answer(url)),
    })
  }

  private contextClass(): () => object {
    const fake = this
    return function AudioContext() {
      return {
        get currentTime() {
          return fake.now
        },
        destination: node(),
        resume: () => {
          fake.running = true
          return Promise.resolve()
        },
        suspend: () => {
          fake.running = false
          return Promise.resolve()
        },
        createBufferSource: () => {
          const source = node()
          fake.sources.push(source)
          return source
        },
        createBiquadFilter: node,
        createGain: node,
        createDynamicsCompressor: node,
        decodeAudioData: () => Promise.resolve({ duration: FakeAudio.LENGTH }),
      }
    }
  }
  private answer(url: string): object {
    const query = new URL(url, 'http://test').searchParams
    this.requests.push({ file: query.get('f') ?? '', rate: Number(query.get('speed')) })
    if (this.broken) return { ok: false, status: 400, text: () => Promise.resolve('gone') }
    return { ok: true, arrayBuffer: () => Promise.resolve(new ArrayBuffer(8)) }
  }
}
