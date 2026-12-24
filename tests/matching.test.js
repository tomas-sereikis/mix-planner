import test from 'node:test';
import assert from 'node:assert/strict';
import { fitting, plain } from '../ui/matching.js';

const T = (title, bpm, key, over = {}) => ({
  title,
  artist: 'Tiësto',
  bpm,
  key,
  folder: 'Trance',
  year: 2024,
  added: 1000,
  stars: 0,
  plays: 0,
  find: plain(`Tiësto ${title}`),
  ...over,
});
const lib = [
  T('Same', 150, '8m', { stars: 2 }),
  T('Near tempo', 148, '8m'),
  T('Neighbour', 150, '9m', { year: 2005, stars: 5 }),
  T('Other mode', 151, '8d', { folder: 'House' }),
  T('Boost', 150, '10m', { added: 9000 }),
  T('Clash', 150, '3m'),
  T('Too slow', 128, '8m'),
  T('No tempo', null, '8m'),
  T('No key', 150, ''),
];
const names = o => fitting(lib, { key: '8m', bpm: 150, tol: 6, ...o }).map(x => x.t.title);

test('offers matching keys and tempos, best first', () =>
  assert.deepEqual(names(), ['Same', 'Near tempo', 'Neighbour', 'Other mode', 'Boost']));
test('a narrower tempo range offers fewer tracks', () => assert.deepEqual(names({ tol: 1 }), ['Same', 'Neighbour', 'Other mode', 'Boost']));
test('without a key everything shows in library order', () =>
  assert.deepEqual(
    names({ key: null, tol: null }),
    lib.map(t => t.title),
  ));
test('search ignores key, tempo, accents and word order', () => {
  assert.deepEqual(names({ text: 'clash TIESTO' }), ['Clash']);
  assert.deepEqual(names({ text: '  slow  too ' }), ['Too slow']);
  assert.deepEqual(names({ text: 'nothing here' }), []);
});
test('filters by year, date added, folder and tracks already used', () => {
  assert.deepEqual(names({ year: -2010 }), ['Neighbour']);
  assert.ok(!names({ year: 2020 }).includes('Neighbour'));
  assert.deepEqual(names({ since: 5000 }), ['Boost']);
  assert.deepEqual(names({ folder: 'House' }), ['Other mode']);
  assert.ok(!names({ used: new Set([lib[0]]) }).includes('Same'));
});
test('sorting by column', () => {
  assert.equal(names({ sort: 'stars' })[0], 'Neighbour');
  assert.equal(names({ sort: 'added' })[0], 'Boost');
  assert.deepEqual(names({ sort: 't' }), ['Boost', 'Near tempo', 'Neighbour', 'Other mode', 'Same']);
  assert.deepEqual(names({ sort: 'key' }).slice(0, 3), ['Same', 'Near tempo', 'Other mode']);
  assert.equal(names({ key: null, tol: null, sort: 'key' }).at(-1), 'No key');
});
