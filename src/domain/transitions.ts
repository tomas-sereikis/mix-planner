/** Low, mid, high and volume, each 0..1 */
export type Gains = readonly [low: number, mid: number, high: number, volume: number]
export const SILENT: Gains = [0, 0, 0, 0]

/** How one track goes over into the next */
export interface TransitionShape {
  /** Where the bass changes over, 0..1 of the overlap; usually on the drop */
  swap: number
  /** Volume the incoming track has risen to from 0 when it reaches the swap; there it jumps to full. null: it comes in at once */
  inLevel: number | null
  /** Volume the outgoing track drops to at the swap, and falls to 0 from. null: full until just before its end */
  outLevel: number | null
}

/** EQ and volume of the incoming track at `p` 0..1 of the overlap */
export function incoming(p: number, { swap, inLevel }: TransitionShape): Gains {
  const gradual = Math.min(1, 0.6 + (p / 0.25) * 0.4),
    volume = inLevel === null ? gradual : p < swap ? inLevel * (p / swap) : 1
  return [p < swap ? 0 : 1, Math.min(1, 0.3 + (p / 0.4) * 0.7), Math.min(1, 0.2 + (p / 0.3) * 0.8), volume]
}

/** EQ and volume of the outgoing track */
export function outgoing(p: number, { swap, outLevel }: TransitionShape): Gains {
  const late = p < 0.9 ? 1 : 1 - (p - 0.9) / 0.1,
    volume = outLevel === null ? late : p < swap ? 1 : swap < 1 ? outLevel * ((1 - p) / (1 - swap)) : 0
  return [p < swap ? 1 : 0, p < 0.85 ? 1 : 1 - ((p - 0.85) / 0.15) * 0.7, p < 0.7 ? 1 : 1 - (p - 0.7) / 0.3, volume]
}
