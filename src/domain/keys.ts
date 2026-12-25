/** What going from one key to another does; the better they sound together, the lower */
export const KeyRelation = {
  Same: 0,
  /** A step on the wheel either way, or the other mode at the same place */
  Neighbour: 1,
  /** Up a whole tone */
  Boost: 2,
  /** Up a semitone */
  Lift: 3,
  /** The other mode a step away, or on the same note */
  Mood: 4,
  /** Down a whole tone or a semitone */
  Drop: 5,
  Clash: 9,
} as const
export type KeyRelation = (typeof KeyRelation)[keyof typeof KeyRelation]

/** Open Key: "m" minor, "d" major */
export type KeyMode = 'm' | 'd'

/** Which relations the list is to offer */
export const KEY_CHOICES = {
  matching: [KeyRelation.Same, KeyRelation.Neighbour, KeyRelation.Boost],
  exact: [KeyRelation.Same],
  smooth: [KeyRelation.Same, KeyRelation.Neighbour],
  up: [KeyRelation.Boost, KeyRelation.Lift],
  down: [KeyRelation.Drop],
  mood: [KeyRelation.Mood],
} as const satisfies Record<string, readonly KeyRelation[]>
export type KeyChoice = keyof typeof KEY_CHOICES
export const isKeyChoice = (name: string | null): name is KeyChoice => !!name && name in KEY_CHOICES

/** By steps clockwise on the wheel, within a mode. A step is a fifth, so seven of them are a semitone */
const STEPS: Record<number, KeyRelation> = {
  0: KeyRelation.Same,
  1: KeyRelation.Neighbour,
  11: KeyRelation.Neighbour,
  2: KeyRelation.Boost,
  7: KeyRelation.Lift,
  10: KeyRelation.Drop,
  5: KeyRelation.Drop,
}
/** The same into the other mode. Minor to major on the same note is three steps on, major to minor three back */
const MOOD_STEPS: Record<KeyMode, readonly number[]> = { m: [1, 11, 3], d: [1, 11, 9] }

export const parseKey = (key: string): [number, KeyMode] => [Number.parseInt(key, 10), key.endsWith('d') ? 'd' : 'm']

/** Going from one key to another on the Open Key wheel */
export function relate(from: string, to: string): KeyRelation {
  if (!from || !to) return KeyRelation.Clash
  const [fromNumber, fromMode] = parseKey(from),
    [toNumber, toMode] = parseKey(to),
    steps = (toNumber - fromNumber + 12) % 12
  if (fromMode === toMode) return STEPS[steps] ?? KeyRelation.Clash
  if (!steps) return KeyRelation.Neighbour
  return MOOD_STEPS[fromMode].includes(steps) ? KeyRelation.Mood : KeyRelation.Clash
}
