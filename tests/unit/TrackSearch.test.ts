import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { KeyChoice } from '#domain/keys'
import type { Track } from '#domain/Track'
import { type TrackCriteria, TrackSearch } from '#domain/TrackSearch'
import { Fixtures } from '#unit/Fixtures'

const make = (title: string, over: Partial<Track> = {}): Track => ({
  ...Fixtures.track(150, { title, file: `/music/${title}.flac`, artist: 'Tiësto', folder: 'Trance', added: 1000 }),
  ...over,
})
const lib = [
  make('Same', { stars: 2 }),
  make('Near tempo', { bpm: 148 }),
  make('Neighbour', { key: '9m', year: 2005, stars: 5 }),
  make('Other mode', { bpm: 151, key: '8d', folder: 'House' }),
  make('Boost', { key: '10m', added: 9000 }),
  make('Clash', { key: '3m' }),
  make('Too slow', { bpm: 128 }),
  make('No tempo', { bpm: null }),
  make('No key', { key: '' }),
]
const names = (criteria: Partial<TrackCriteria> = {}): string[] =>
  new TrackSearch({ key: '8m', bpm: 150, tolerance: 6, ...criteria }).in(lib).map((m) => m.track.title)

test('offers matching keys and tempos, best first', () =>
  assert.deepEqual(names(), ['Same', 'Near tempo', 'Neighbour', 'Other mode', 'Boost']))
test('a narrower tempo range offers fewer tracks', () =>
  assert.deepEqual(names({ tolerance: 1 }), ['Same', 'Neighbour', 'Other mode', 'Boost']))
test('exact offers only the very same key', () => {
  assert.deepEqual(names({ keyChoice: 'exact' }), ['Same', 'Near tempo'])
  assert.deepEqual(names({ keyChoice: 'exact', key: null, tolerance: null }).length, lib.length)
  assert.deepEqual(names({ keyChoice: 'exact', text: 'clash' }), ['Clash'])
})
test('energy, mood and smooth offer their own keys', () => {
  const wheel = ['m', 'd'].flatMap((mode) =>
    Array.from({ length: 12 }, (_, i) => make(`${i + 1}${mode}`, { key: `${i + 1}${mode}` }))
  )
  const offered = (key: string, keyChoice: KeyChoice): string[] =>
    new TrackSearch({ key, bpm: 150, tolerance: null, keyChoice })
      .in(wheel)
      .map((m) => m.track.key)
      .sort()
  assert.deepEqual(offered('8m', 'smooth'), ['7m', '8d', '8m', '9m'])
  assert.deepEqual(offered('8m', 'up'), ['10m', '3m'])
  assert.deepEqual(offered('8m', 'down'), ['1m', '6m'])
  assert.deepEqual(offered('8m', 'mood'), ['11d', '7d', '9d'])
  assert.deepEqual(offered('11d', 'mood'), ['10m', '12m', '8m'], 'and back')
  assert.deepEqual(offered('8m', 'matching'), ['10m', '7m', '8d', '8m', '9m'])
})
test('any tempo still keeps to the key', () => {
  const found = names({ tolerance: null })
  assert.ok(found.includes('Too slow') && found.includes('No tempo') && !found.includes('Clash'))
})
test('without a key everything shows in library order', () =>
  assert.deepEqual(
    names({ key: null, tolerance: null }),
    lib.map((t) => t.title)
  ))
test('search ignores key, tempo, accents and word order', () => {
  assert.deepEqual(names({ text: 'clash TIESTO' }), ['Clash'])
  assert.deepEqual(names({ text: '  slow  too ' }), ['Too slow'])
  assert.deepEqual(names({ text: 'nothing here' }), [])
})
test('filters by year, date added, folder and tracks already used', () => {
  assert.deepEqual(names({ year: -2010 }), ['Neighbour'])
  assert.ok(!names({ year: 2020 }).includes('Neighbour'))
  assert.deepEqual(names({ since: 5000 }), ['Boost'])
  assert.deepEqual(names({ folders: ['House'] }), ['Other mode'])
  assert.equal(names({ folders: ['House', 'Trance'] }).length, names().length)
  assert.ok(!names({ used: new Set([lib[0]]) }).includes('Same'))
})
test('marked tracks show whatever their key, tempo and folder', () => {
  const only = (t: Track): boolean => ['Clash', 'Too slow', 'Same'].includes(t.title)
  assert.deepEqual(names({ only, folders: ['House'] }), ['Same', 'Too slow', 'Clash'])
  assert.deepEqual(names({ only, used: new Set([lib[0]]) }), ['Too slow', 'Clash'])
  assert.deepEqual(names({ only, text: 'slow' }), ['Too slow'])
})
test('tracks that sound alike come nearest first, within the filters', () => {
  const near = new Map([
    ['Boost', 0.2],
    ['Same', 0.5],
    ['Clash', 0.1],
  ])
  const alike = (t: Track): number | undefined => near.get(t.title)
  assert.deepEqual(names({ alike }), ['Boost', 'Same'])
  assert.deepEqual(names({ alike, anyKey: true }), ['Clash', 'Boost', 'Same'])
  assert.deepEqual(names({ alike, key: null, tolerance: null }), ['Clash', 'Boost', 'Same'])
})
test('a hidden track is found nowhere but among the hidden', () => {
  const track = make('Gone', { hidden: true })
  const search = (criteria: Partial<TrackCriteria>): number =>
    new TrackSearch({ key: null, bpm: 150, tolerance: null, ...criteria }).in([track]).length
  assert.equal(search({}), 0)
  assert.equal(search({ text: 'gone' }), 0)
  assert.equal(search({ only: (t) => t.hidden }), 1)
})
test('sorting by column', () => {
  assert.equal(names({ sort: 'stars' })[0], 'Neighbour')
  assert.equal(names({ sort: 'added' })[0], 'Boost')
  assert.deepEqual(names({ sort: 'title' }), ['Boost', 'Near tempo', 'Neighbour', 'Other mode', 'Same'])
  assert.deepEqual(names({ sort: 'key' }).slice(0, 3), ['Same', 'Near tempo', 'Other mode'])
  assert.equal(names({ key: null, tolerance: null, sort: 'key' }).at(-1), 'No key')
})
