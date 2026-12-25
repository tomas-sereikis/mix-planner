import { KEY_CHOICES, type KeyChoice, KeyRelation, parseKey, relate } from '#domain/keys'
import type { Track } from '#domain/Track'

export type TrackField = 'title' | 'artist' | 'folder'
export type TrackNumber = 'bpm' | 'stars' | 'plays' | 'year' | 'added'
export type SortBy = 'match' | 'key' | TrackField | TrackNumber

export interface TrackCriteria {
  /** null: any key */
  key: string | null
  /** Tracks in any key; `key` still tells how they go with it */
  anyKey?: boolean
  /** Which keys go after it */
  keyChoice?: KeyChoice
  bpm: number
  /** Tempo distance in %, null: any tempo */
  tolerance: number | null
  /** Looks through the whole library, whatever the key and tempo */
  text?: string
  /** Positive: that year and newer; negative: up to that year; 0: any */
  year?: number
  /** Unix seconds */
  since?: number
  /** None: any */
  folders?: readonly string[]
  /** Shows just these, whatever the key, tempo, year and folder */
  only?: (track: Track) => boolean
  /** Only tracks it knows a distance for, the nearest first */
  alike?: (track: Track) => number | undefined
  used?: ReadonlySet<Track>
  sort?: SortBy
}
export interface Match {
  track: Track
  relation: KeyRelation
  /** Tempo distance in % */
  distance: number
}
type Compare = (a: Match, b: Match) => number

/** Lower case without accents, so "tiesto" finds "Tiësto" */
export const plain = (text: string): string =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()

const keyOrder = ({ key }: Track): number => {
  if (!key) return 99
  const [number, mode] = parseKey(key)
  return number * 2 + (mode === 'd' ? 1 : 0)
}

/** Which library tracks to offer, and in what order */
export class TrackSearch {
  readonly #criteria: TrackCriteria
  readonly #words: string[]
  /** Searchable text of every track met so far */
  static readonly #texts = new WeakMap<Track, string>()

  constructor(criteria: TrackCriteria) {
    this.#criteria = criteria
    this.#words = plain(criteria.text ?? '')
      .split(/\s+/)
      .filter(Boolean)
  }

  in(tracks: Iterable<Track>): Match[] {
    const { key, bpm } = this.#criteria,
      matches: Match[] = []
    for (const track of tracks) {
      if (!this.#passesFilters(track)) continue
      const match = {
        track,
        relation: key ? relate(key, track.key) : KeyRelation.Clash,
        distance: track.bpm ? (Math.abs(track.bpm - bpm) / bpm) * 100 : 999,
      }
      const wanted = this.#words.length ? this.#hasWords(track) : this.#criteria.only || this.#fits(match)
      if (wanted) matches.push(match)
    }
    const compare = this.#comparison()
    return compare ? matches.sort(compare) : matches
  }

  #passesFilters(track: Track): boolean {
    const { only, alike, used, folders = [], since, year = 0 } = this.#criteria
    if (alike && alike(track) === undefined) return false
    if (only) return only(track) && !used?.has(track)
    if (track.hidden) return false
    if (used?.has(track) || (folders.length > 0 && !folders.includes(track.folder)) || (since && track.added < since))
      return false
    if (!year) return true
    return !!track.year && (year > 0 ? track.year >= year : track.year <= -year)
  }
  #hasWords(track: Track): boolean {
    let text = TrackSearch.#texts.get(track)
    if (text === undefined) {
      text = plain(`${track.artist} ${track.title} ${track.file.split('/').pop() ?? ''}`)
      TrackSearch.#texts.set(track, text)
    }
    return this.#words.every((word) => text.includes(word))
  }
  #fits({ relation, distance }: Match): boolean {
    const { key, anyKey, keyChoice = 'matching', tolerance } = this.#criteria,
      wanted: readonly KeyRelation[] = KEY_CHOICES[keyChoice]
    return (!key || anyKey || wanted.includes(relation)) && (tolerance === null || distance <= tolerance)
  }
  /** null: the order of the library */
  #comparison(): Compare | null {
    const { sort = 'match', key, alike } = this.#criteria
    if (alike && sort === 'match') return (a, b) => (alike(a.track) ?? 0) - (alike(b.track) ?? 0)
    switch (sort) {
      case 'match':
        return key ? (a, b) => a.relation - b.relation || a.distance - b.distance : null
      case 'key':
        return (a, b) => keyOrder(a.track) - keyOrder(b.track)
      case 'title':
      case 'artist':
      case 'folder':
        // Empty ones last
        return (a, b) => Number(!a.track[sort]) - Number(!b.track[sort]) || a.track[sort].localeCompare(b.track[sort])
      default:
        return (a, b) => (b.track[sort] ?? 0) - (a.track[sort] ?? 0)
    }
  }
}
