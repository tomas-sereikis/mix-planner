import { KeyRelation } from '#domain/keys'
import type { Match, SortBy } from '#domain/TrackSearch'
import type { Alike, Api } from '#services/Api'
import { escapeHtml } from '#ui/dom'
import { KEY_TONES } from '#ui/keyTones'

interface RowState {
  /** Highlighted */
  current: boolean
  /** Marked for this mix */
  maybe: boolean
  /** How it compares with the track looked for */
  alike: Alike | undefined
}
interface Column {
  label: string
  sort?: SortBy
  right?: boolean
}
const COLUMNS: readonly Column[] = [
  { label: '#' },
  { label: '' },
  { label: 'Title', sort: 'title' },
  { label: '' },
  { label: 'BPM', sort: 'bpm', right: true },
  { label: 'Key', sort: 'key' },
  { label: 'Rating', sort: 'stars' },
  { label: 'Plays', sort: 'plays', right: true },
  { label: 'Year', sort: 'year', right: true },
  { label: 'Added', sort: 'added' },
  { label: 'Folder', sort: 'folder' },
  { label: '' },
]
const NO_TEMPO = ' title="The tempo of this track is not known yet. Until then you can only listen to it"'
const MEASURED = ' title="Not analysed in Traktor: the BPM and key were worked out here"'
const PARTS = ['KICK', 'BASS', 'GROOVE', 'COLOR']
const STARS = [1, 2, 3, 4, 5]
const NEW_FOR = 30 * 86_400

const date = (seconds: number): string => (seconds ? new Date(seconds * 1000).toISOString().slice(0, 10) : '')

/** One track of the list, and the headings above */
export class TrackRow {
  readonly #api: Api

  constructor(api: Api) {
    this.#api = api
  }

  html({ track, relation }: Match, index: number, { current, maybe, alike }: RowState): string {
    const { bpm, key, stars, plays, year, added, folder, title, artist, hidden, measured } = track,
      isNew = added > Date.now() / 1000 - NEW_FOR,
      tone = relation === KeyRelation.Clash ? '' : ` style="color:var(--${KEY_TONES[relation]})"`
    return (
      `<div class="rw ${current ? 'cur' : ''} ${maybe ? 'maybe' : ''} ${bpm ? '' : 'off'}" data-i="${index}"${bpm ? '' : NO_TEMPO}><div class="dm num no" title="Maybe for this mix (N)"><b>${index + 1}</b><i>⚑</i></div>` +
      `<div class="cv" title="Listen (P)"><img loading="lazy" decoding="async" draggable="false" alt="" src="${escapeHtml(this.#api.coverUrl(track))}"><i class="pb">▶</i></div>` +
      `<div class="ta"><div class="t1">${escapeHtml(title)}${isNew ? '<span class="new">NEW</span>' : ''}</div><div class="t2">${alike ? this.#parts(alike) : ''}${escapeHtml(artist)}</div></div>` +
      '<div class="wv" title="Click to play from here"><canvas></canvas><i></i></div>' +
      `<div class="r num"${measured ? MEASURED : ''}>${bpm ? bpm.toFixed(1) : 'NO BPM'}</div><div class="kc"${tone}${key ? ` data-key="${escapeHtml(key)}" title="Show what goes after ${escapeHtml(key)}"` : ''}>${escapeHtml(key || '—')}</div>` +
      `<div class="st" title="Rate; the same star again takes it off">${STARS.map((n) => `<b class="${n <= stars ? 'lit' : ''}" data-star="${n}">★</b>`).join('')}</div><div class="r num dm">${plays || ''}</div>` +
      `<div class="r num dm">${year ?? ''}</div><div class="num dm">${date(added)}</div><div class="dm fo">${escapeHtml(folder)}</div>` +
      `<div class="hide" title="${hidden ? 'Show it in the lists again' : 'Never show this track again'}">${hidden ? '↺' : '×'}</div></div>`
    )
  }
  /** Which parts are really close */
  #parts({ close }: Alike): string {
    const names = PARTS.filter((_, i) => close[i])
    return names.map((name) => `<span class="part">${name}</span>`).join('')
  }
  static headings(sorted: SortBy): string {
    const link = (label: string, sort: SortBy): string =>
      `<span class="${sorted === sort ? 's' : ''}" data-k="${sort}">${label}${sorted === sort ? ' ▾' : ''}</span>`
    return COLUMNS.map(({ label, sort, right }) => {
      if (sort === 'title')
        return `<div style="margin-left:12px">${link('Title', 'title')} &nbsp;/&nbsp; ${link('Artist', 'artist')}</div>`
      return `<div class="${right ? 'r' : ''}">${sort ? link(label, sort) : label}</div>`
    }).join('')
  }
}
