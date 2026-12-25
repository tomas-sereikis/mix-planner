import type { Page } from '@playwright/test'

/** Has Rust render every clip, and measures how far its kicks are from the master beat */
export class KickMeter {
  readonly #page: Page

  constructor(page: Page) {
    this.#page = page
  }

  /** Milliseconds after the beat, a number per clip */
  async measure(): Promise<number[]> {
    const count = await this.#page.evaluate(() => mixPlanner.mix.clips.length)
    const late: number[] = []
    for (let j = 0; j < count; j++) {
      const { rises, phases, beat } = await this.#rises(j)
      late.push(KickMeter.#place(rises, phases, beat))
    }
    return late
  }

  /** How much louder the mids get at every step of the clip, played flat */
  #rises(index: number) {
    return this.#page.evaluate(async (j) => {
      const { mix, player } = mixPlanner
      const { start, end } = mix.clips[j]
      const [rate, hop] = [22_050, 64]
      const part = { ...player.partsOf(mix)[j], at: 0, fades: [] }
      const reply = await fetch('/api/sound/render', {
        method: 'POST',
        body: JSON.stringify({ turn: 0, parts: [part] }),
      })
      const rendered = new Float32Array(await reply.arrayBuffer())
      const context = new OfflineAudioContext(1, Math.ceil((mix.toClock(end) - mix.toClock(start)) * rate), rate)
      const buffer = context.createBuffer(2, rendered.length / 2, 44_100)
      for (const channel of [0, 1])
        buffer.copyToChannel(
          rendered.filter((_, i) => i % 2 === channel),
          channel
        )
      const source = new AudioBufferSourceNode(context, { buffer })
      source
        .connect(new BiquadFilterNode(context, { type: 'bandpass', frequency: 500, Q: 0.5 }))
        .connect(context.destination)
      source.start()
      const sound = (await context.startRendering()).getChannelData(0)
      const levels = Array.from({ length: Math.floor(sound.length / hop) }, (_, i) => {
        let power = 0
        for (const v of sound.subarray(i * hop, (i + 1) * hop)) power += v * v
        return Math.log(Math.sqrt(power / hop) + 0.01)
      })
      const rises = levels.map((level, i) => (i < 3 ? 0 : Math.max(0, level - levels[i - 3])))
      const beat = 60 / mix.bpm
      // Where in its beat the master is at every step, also while the tempo changes
      const phases = rises.map((_, i) => (mix.fromClock(mix.toClock(start) + (i * hop) / rate) / beat) % 1)
      return { rises, phases, beat }
    }, index)
  }
  /** Folds the rises onto one beat and finds where most of them are */
  static #place(rises: number[], phases: number[], beat: number): number {
    const bins = new Array<number>(200).fill(0)
    for (const [i, rise] of rises.entries()) bins[Math.floor(phases[i] * bins.length) % bins.length] += rise
    const around = bins.map((_, i) => [-2, -1, 0, 1, 2].reduce((sum, k) => sum + bins.at((i + k) % bins.length)!, 0))
    const share = (around.indexOf(Math.max(...around)) + 0.5) / bins.length
    return Math.round((share > 0.5 ? share - 1 : share) * beat * 1000)
  }
}
