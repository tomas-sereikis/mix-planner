import { KeyRelation } from '#domain/keys'

/** Colour of a key by what going to it does: the names are CSS variables */
export const KEY_TONES: Record<KeyRelation, 'ok' | 'en' | 'md' | 'dn' | 'no'> = {
  [KeyRelation.Same]: 'ok',
  [KeyRelation.Neighbour]: 'ok',
  [KeyRelation.Boost]: 'en',
  [KeyRelation.Lift]: 'en',
  [KeyRelation.Mood]: 'md',
  [KeyRelation.Drop]: 'dn',
  [KeyRelation.Clash]: 'no',
}
