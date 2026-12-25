/** Low, mid, high and volume, each 0..1 */
export type Gains = readonly [low: number, mid: number, high: number, volume: number]
export const SILENT: Gains = [0, 0, 0, 0]

/** How one track goes over into the next */
export interface TransitionShape {
  /** Where the bass changes over, 0..1 of the overlap; usually on the drop */
  swap: number
  /** Volume the incoming track starts at. null: from nothing, or as usual when `inLevel` is not set either */
  inFrom: number | null
  /** Volume it has reached at the swap; there it jumps to full. null: full */
  inLevel: number | null
  /** Volume the outgoing track drops to at the swap. null: it stays full */
  outLevel: number | null
  /** Volume it ends at. null: silence */
  outTo: number | null
}

export type LevelName = 'inFrom' | 'inLevel' | 'outLevel' | 'outTo'
/** Where the usual rise of an incoming track begins */
const USUAL_START = 0.6

/** The volume in force, also where none was set by hand */
export function levelOf(shape: TransitionShape, name: LevelName): number {
  if (name === 'inFrom') return shape.inFrom ?? (shape.inLevel === null ? USUAL_START : 0)
  return shape[name] ?? (name === 'outTo' ? 0 : 1)
}

/** EQ and volume of the incoming track at `p` 0..1 of the overlap */
export function incoming(p: number, shape: TransitionShape): Gains {
  const { swap, inFrom, inLevel } = shape,
    usual = Math.min(1, USUAL_START + (p / 0.25) * (1 - USUAL_START)),
    from = levelOf(shape, 'inFrom'),
    ramp = p < swap ? from + (levelOf(shape, 'inLevel') - from) * (p / swap) : 1,
    volume = inFrom === null && inLevel === null ? usual : ramp
  return [p < swap ? 0 : 1, Math.min(1, 0.3 + (p / 0.4) * 0.7), Math.min(1, 0.2 + (p / 0.3) * 0.8), volume]
}

/** EQ and volume of the outgoing track */
export function outgoing(p: number, shape: TransitionShape): Gains {
  const { swap, outLevel, outTo } = shape,
    usual = p < 0.9 ? 1 : 1 - (p - 0.9) / 0.1,
    to = levelOf(shape, 'outTo'),
    left = swap < 1 ? (1 - p) / (1 - swap) : 0,
    ramp = p < swap ? 1 : to + (levelOf(shape, 'outLevel') - to) * left,
    volume = outLevel === null && outTo === null ? usual : ramp
  return [p < swap ? 1 : 0, p < 0.85 ? 1 : 1 - ((p - 0.85) / 0.15) * 0.7, p < 0.7 ? 1 : 1 - (p - 0.7) / 0.3, volume]
}
