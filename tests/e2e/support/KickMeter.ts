import type { Page } from '@playwright/test'
import type { Mix } from '#domain/Mix'

/** Renders every clip with the app's own scheduling, and measures how far its kicks are from the master beat */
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
      const { mix, sounds } = mixPlanner
      const { start, end } = mix.clips[j]
      const [rate, hop] = [22_050, 64]
      const context = new OfflineAudioContext(1, Math.ceil((mix.toClock(end) - mix.toClock(start)) * rate), rate)
      const mids = new BiquadFilterNode(context, { type: 'bandpass', frequency: 500, Q: 0.5 })
      mids.connect(context.destination)
      const flat = Object.assign(new (mix.constructor as typeof Mix)(), { tempo: mix.tempo, gains: () => [1, 1, 1, 1] })
      flat.clips.push(...mix.clips)
      flat.layout()
      const buffer = await sounds.get(mix, mix.clips[j])
      mixPlanner.player.channel({ context, mix: flat, clip: mix.clips[j], buffer, output: mids }).start(0, start)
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
