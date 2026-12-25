/** How well two keys go together; lower is better */
export const KeyRelation = { Same: 0, Neighbour: 1, Boost: 2, Clash: 9 } as const
export type KeyRelation = (typeof KeyRelation)[keyof typeof KeyRelation]

/** Open Key: "m" minor, "d" major */
export type KeyMode = 'm' | 'd'

export const parseKey = (key: string): [number, KeyMode] => [Number.parseInt(key, 10), key.endsWith('d') ? 'd' : 'm']

/** Going from one key to another on the Open Key wheel */
export function relate(from: string, to: string): KeyRelation {
  if (!from || !to) return KeyRelation.Clash
  const [fromNumber, fromMode] = parseKey(from),
    [toNumber, toMode] = parseKey(to)
  if (fromMode !== toMode) return fromNumber === toNumber ? KeyRelation.Neighbour : KeyRelation.Clash
  switch ((toNumber - fromNumber + 12) % 12) {
    case 0:
      return KeyRelation.Same
    case 1:
    case 11:
      return KeyRelation.Neighbour
    case 2:
      return KeyRelation.Boost
    default:
      return KeyRelation.Clash
  }
}
