/** Low, mid, high and volume, each 0..1 */
export type Gains = readonly [low: number, mid: number, high: number, volume: number]
export const SILENT: Gains = [0, 0, 0, 0]

/** What can be faded in a transition, in the order of Gains */
export const BANDS = ['low', 'mid', 'high', 'volume'] as const
export type Band = (typeof BANDS)[number]

/** One band 0..1 on the two tracks, with a straight line between each pair */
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

/** The basses change over at the swap, the volumes cross, and the rest of the EQ is left alone */
export const USUAL_LEVELS: Readonly<Record<Band, Readonly<Levels>>> = {
  low: { inFrom: 0, inLevel: 0, outLevel: 0, outTo: 0 },
  mid: { inFrom: 1, inLevel: 1, outLevel: 1, outTo: 1 },
  high: { inFrom: 1, inLevel: 1, outLevel: 1, outTo: 1 },
  volume: { inFrom: 0, inLevel: 1, outLevel: 1, outTo: 0 },
}
export const usualLevels = (): Record<Band, Levels> => ({
  low: { ...USUAL_LEVELS.low },
  mid: { ...USUAL_LEVELS.mid },
  high: { ...USUAL_LEVELS.high },
  volume: { ...USUAL_LEVELS.volume },
})

/** How one track goes over into the next */
export interface TransitionShape {
  /** Where the bass changes over, 0..1 of the overlap; usually on the drop */
  readonly swap: number
  readonly levels: Readonly<Record<Band, Readonly<Levels>>>
}

/** EQ and volume of the incoming track at `p` 0..1 of the overlap */
export function incoming(p: number, { swap, levels }: TransitionShape): Gains {
  const at = ({ inFrom, inLevel }: Levels): number => (p < swap ? inFrom + (inLevel - inFrom) * (p / swap) : 1)
  return [at(levels.low), at(levels.mid), at(levels.high), at(levels.volume)]
}

/** EQ and volume of the outgoing track */
export function outgoing(p: number, { swap, levels }: TransitionShape): Gains {
  const left = swap < 1 ? (1 - p) / (1 - swap) : 0,
    at = ({ outLevel, outTo }: Levels): number => (p < swap ? 1 : outTo + (outLevel - outTo) * left)
  return [at(levels.low), at(levels.mid), at(levels.high), at(levels.volume)]
}
