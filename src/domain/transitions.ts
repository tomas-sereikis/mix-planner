/** Low, mid, high and volume, each 0..1 */
export type Gains = readonly [low: number, mid: number, high: number, volume: number]
export const SILENT: Gains = [0, 0, 0, 0]

/** Volumes 0..1 of the two tracks, with a straight line between each pair */
export interface Levels {
  /** The incoming track starts at this */
  inFrom: number
  /** and has reached this at the swap, where it jumps to full */
  inLevel: number
  /** The outgoing track drops to this at the swap */
  outLevel: number
  /** and ends at this */
  outTo: number
}
export type LevelName = keyof Levels
export const USUAL_LEVELS: Readonly<Levels> = { inFrom: 0, inLevel: 1, outLevel: 1, outTo: 0 }

/** How one track goes over into the next */
export interface TransitionShape extends Levels {
  /** Where the bass changes over, 0..1 of the overlap; usually on the drop */
  swap: number
}

/** EQ and volume of the incoming track at `p` 0..1 of the overlap */
export function incoming(p: number, { swap, inFrom, inLevel }: TransitionShape): Gains {
  return [
    p < swap ? 0 : 1,
    Math.min(1, 0.3 + (p / 0.4) * 0.7),
    Math.min(1, 0.2 + (p / 0.3) * 0.8),
    p < swap ? inFrom + (inLevel - inFrom) * (p / swap) : 1,
  ]
}

/** EQ and volume of the outgoing track */
export function outgoing(p: number, { swap, outLevel, outTo }: TransitionShape): Gains {
  const left = swap < 1 ? (1 - p) / (1 - swap) : 0
  return [
    p < swap ? 1 : 0,
    p < 0.85 ? 1 : 1 - ((p - 0.85) / 0.15) * 0.7,
    p < 0.7 ? 1 : 1 - (p - 0.7) / 0.3,
    p < swap ? 1 : outTo + (outLevel - outTo) * left,
  ]
}
