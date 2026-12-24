// Which library tracks to offer, and in what order
import { rel, splitKey } from './model.js';

// Lower case without accents, so "tiesto" finds "Tiësto"
export const plain = s =>
  s
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

const keyNo = t => {
  if (!t.key) return 99;
  const [n, m] = splitKey(t.key);
  return n * 2 + (m === 'd' ? 1 : 0);
};
const TEXT = { t: 'title', a: 'artist', folder: 'folder' };

function compare(sort, matching) {
  const field = TEXT[sort];
  if (field) return (a, b) => Number(!a.t[field]) - Number(!b.t[field]) || a.t[field].localeCompare(b.t[field]);
  if (sort === 'key') return (a, b) => keyNo(a.t) - keyNo(b.t);
  if (sort !== 'match') return (a, b) => (b.t[sort] || 0) - (a.t[sort] || 0);
  return matching ? (a, b) => a.r - b.r || a.b - b.b : null;
}

/**
 * key / tol null: any key and tempo. A text search looks through the whole library, whatever the key.
 * year > 0: that year and newer; year < 0: up to that year. since: unix seconds.
 * Gives [{ t: track, r: key relation, b: tempo distance in % }]
 */
export function fitting(tracks, { key, bpm, tol, text = '', year = 0, since = 0, folder = '', used = new Set(), sort = 'match' }) {
  const words = plain(text).split(/\s+/).filter(Boolean);
  const inYears = t => !year || (year > 0 ? t.year >= year : t.year && t.year <= -year);
  const kept = t => !used.has(t) && (!folder || t.folder === folder) && (!since || t.added >= since) && inYears(t);
  const out = [];
  for (const t of tracks) {
    if (!kept(t)) continue;
    const r = key ? rel(key, t.key) : 9,
      b = t.bpm ? (Math.abs(t.bpm - bpm) / bpm) * 100 : 999;
    if (words.length ? words.every(w => t.find.includes(w)) : (!key || r <= 2) && (tol === null || b <= tol)) out.push({ t, r, b });
  }
  const by = compare(sort, key);
  return by ? out.sort(by) : out;
}
