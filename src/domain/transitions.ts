import { clamp } from '#domain/math'

/** Low, mid, high and volume, each 0..1 */
export type Gains = readonly [low: number, mid: number, high: number, volume: number]
export const SILENT: Gains = [0, 0, 0, 0]

interface Blend {
  leaving: Gains
  incoming: Gains
}
/** `p`: place in the overlap 0..1, `swap`: where the bass changes over */
type Transition = (p: number, swap: number) => Blend

const TRANSITIONS = {
  Bass: (p, swap) => ({
    leaving: [
      p < swap ? 1 : 0,
      p < 0.85 ? 1 : 1 - ((p - 0.85) / 0.15) * 0.7,
      p < 0.7 ? 1 : 1 - (p - 0.7) / 0.3,
      p < 0.9 ? 1 : 1 - (p - 0.9) / 0.1,
    ],
    incoming: [
      p < swap ? 0 : 1,
      Math.min(1, 0.3 + (p / 0.4) * 0.7),
      Math.min(1, 0.2 + (p / 0.3) * 0.8),
      Math.min(1, 0.6 + (p / 0.25) * 0.4),
    ],
  }),
  Blend: (p, swap) => {
    const x = clamp((p - swap) / 0.25 + 0.5, 0, 1)
    return {
      leaving: [1 - x, 1 - x * 0.5, 1 - x * 0.6, Math.min(1, 2 - 2 * p)],
      incoming: [x, 0.5 + x * 0.5, 0.4 + x * 0.6, Math.min(1, p * 2)],
    }
  },
  Cut: (p, swap) => ({ leaving: [1, 1, 1, p < swap ? 1 : 0], incoming: [1, 1, 1, p < swap ? 0 : 1] }),
} satisfies Record<string, Transition>

export type ModeName = keyof typeof TRANSITIONS
export const MODES = Object.keys(TRANSITIONS) as ModeName[]
export const isMode = (name: string): name is ModeName => name in TRANSITIONS
export const blend = (mode: ModeName, p: number, swap: number): Blend => TRANSITIONS[mode](p, swap)
