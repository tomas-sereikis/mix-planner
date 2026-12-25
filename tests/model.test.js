import test from 'node:test';
import assert from 'node:assert/strict';
import { Mix, ends, marks, phrases, pos32, rel, shiftGrid } from '../ui/model.js';

const track = (bpm, over = {}) => {
  const b = 60 / bpm,
    grid = over.grid ?? 0.5;
  return {
    file: `${bpm}-${grid}`,
    title: 'T',
    bpm,
    grid,
    len: grid + 12.5 * 32 * b,
    phrases: Array.from({ length: 13 }, (_, i) => grid + i * 32 * b),
    key: '8m',
    ...over,
  };
};
const close = (a, b, e = 1e-6) => assert.ok(Math.abs(a - b) < e, `${a} ≠ ${b}`);
const mixOf = (...bpms) => {
  const m = new Mix();
  bpms.forEach(b => m.add(track(b)));
  return m;
};
// Mix time of a track's phrase line
const at = (mix, m, l) => m.s + (l - m.inP) / mix.rate(m.t);

test('key relations follow the Open Key wheel', () => {
  assert.equal(rel('8m', '8m'), 0);
  assert.equal(rel('12m', '1m'), 1);
  assert.equal(rel('1m', '12m'), 1);
  assert.equal(rel('8m', '8d'), 1);
  assert.equal(rel('8m', '10m'), 2);
  assert.equal(rel('8m', '6m'), 9);
  assert.equal(rel('8m', '9d'), 9);
  assert.equal(rel('', '8m'), 9);
});
test('a slower track is sped up to the master tempo', () => {
  const m = mixOf(150, 146);
  close(m.rate(m.clips[1].t), 150 / 146);
  close(m.clips[1].e - m.clips[1].s, (12 * 32 * 60) / 150);
});
test('beats and 32s of different tempos fall together', () => {
  const m = mixOf(150, 146, 154);
  for (const j of [1, 2]) {
    assert.equal(m.off32(j), 0);
    const [a, b] = [m.clips[j - 1], m.clips[j]];
    const A = phrases(a.t).map(l => at(m, a, l)),
      first = at(m, b, phrases(b.t)[0]);
    assert.ok(A.some(x => Math.abs(x - first) < 1e-6));
  }
});
test('sliding steps by 4 beats, with Shift the 32s meet', () => {
  const m = mixOf(150, 146),
    s = m.clips[1].s,
    beat = 0.4;
  m.slide(1, s + 7 * beat);
  close(m.clips[1].s, s + 8 * beat);
  assert.equal(m.off32(1), 8);
  m.slide(1, s + 4.4 * beat);
  close(m.clips[1].s, s + 4 * beat);
  assert.equal(m.off32(1), 4);
  m.slide(1, s + 27 * beat, true);
  close(m.clips[1].s, s + 32 * beat);
  assert.equal(m.off32(1), 0);
  m.slide(1, s);
  assert.equal(m.off32(1), 0);
});
test('trimming snaps to 4 beats, keeps 32 beats at least and never passes the end of the file', () => {
  const m = mixOf(150),
    c = m.clips[0],
    b = 0.4;
  m.trim(0, true, 0.5 + 5 * b);
  close(c.inP, 0.5 + 4 * b);
  m.trim(0, true, 1e6);
  assert.ok(c.outP - c.inP >= 32 * b - 1e-6);
  m.trim(0, false, 1e6);
  assert.ok(c.outP <= c.t.len + 0.021);
  assert.ok(c.trimmed);
});
test('cutting at the playhead takes the right track, stays within 2 beats and keeps the 32s together', () => {
  for (let k = 0; k < 40; k++) {
    const m = mixOf(150, 146, 154),
      x = m.clips[1].s + m.len(m.clips[1]) + 3 + k * 0.4, // the second track alone
      there = m.clips[1].inP + (x - m.clips[1].s) * m.rate(m.clips[1].t);
    const left = k % 2 === 0;
    assert.equal(m.cut(left, x), 1);
    assert.ok(Math.abs((left ? m.clips[1].inP : m.clips[1].outP) - there) <= 2.01 * (60 / 146));
    for (const j of [1, 2]) assert.ok(m.clips[j].ov > 0 && m.off32(j) === 0, `cut ${k}, transition ${j}: off ${m.off32(j)}`);
  }
});
test('in a transition the start is cut from the incoming track and the end from the outgoing one', () => {
  const x = m => m.clips[1].s + m.len(m.clips[1]) / 2;
  let m = mixOf(150, 150);
  assert.equal(m.cut(true, x(m)), 1);
  m = mixOf(150, 150);
  assert.equal(m.cut(false, x(m)), 0);
});
test('a track cut short shares its length between both transitions, on the 32', () => {
  for (let k = 0; k < 24; k++) {
    const m = mixOf(150, 146, 154),
      c = m.clips[1];
    m.cut(true, c.s + m.len(c) + 3 + k * 0.4);
    m.cut(false, c.s + (56 + k / 2) * m.bar);
    assert.ok(m.clips[2].s >= m.clips[0].e - 1e-6);
    for (const j of [1, 2]) assert.ok(m.clips[j].ov >= 16 && m.off32(j) === 0, `${k}: ${m.clips[j].ov} bars, off ${m.off32(j)}`);
  }
});
test('cuts keep the 32s together also in a track with a short phrase', () => {
  for (let k = 0; k < 60; k++) {
    const m = mixOf(150, 150, 150),
      c = m.clips[1],
      b = 0.4;
    c.t.phrases = c.t.phrases.map((x, i) => (i > 7 ? x - 24 * b : x));
    m.regrid(c.t);
    m.settle(1, m.around(1));
    const were = [1, 2].map(j => m.off32(j) === 0);
    const j = m.cut(k % 2 === 0, c.s + (c.e - c.s) * (0.3 + (k % 20) * 0.02));
    assert.ok(j >= 0); // 0: an end cut inside the first transition
    [1, 2].forEach((q, i) => were[i] && assert.equal(m.off32(q), 0, `cut ${k}, transition ${q}`));
  }
});
test('a cut that would leave less than 32 beats changes nothing', () => {
  const m = mixOf(150),
    was = JSON.stringify(m);
  assert.equal(m.cut(false, 4), -1);
  assert.equal(m.cut(true, m.total - 4), -1);
  assert.equal(new Mix().cut(true, 0), -1);
  assert.equal(JSON.stringify(m), was);
});
test('a transition moved off the 32 on purpose is left as it is by a cut', () => {
  const m = mixOf(150, 150);
  m.slide(1, m.clips[1].s + 1.6);
  const ov = m.clips[1].ov;
  m.cut(true, m.clips[1].e - 30);
  assert.equal(m.clips[1].ov, Math.min(ov, Math.floor((m.clips[1].e - m.clips[1].s) / m.bar + 1e-6)));
});
test('changing the tempo keeps every transition in bars', () => {
  const m = mixOf(150, 146, 154),
    before = m.clips.map(c => c.s / m.bar);
  m.tempo = 140;
  m.layout();
  m.clips.forEach((c, i) => close(c.s / m.bar, before[i]));
});
test('Bass mode never lets both basses through, and gains stay within 0..1', () => {
  const m = mixOf(150, 146);
  for (const mode of ['Bass', 'Blend', 'Cut']) {
    m.clips[1].mode = mode;
    for (let i = 0; i <= 400; i++) {
      const x = (i / 400) * m.total,
        a = m.gains(0, x),
        b = m.gains(1, x);
      [...a, ...b].forEach(v => assert.ok(v >= -1e-9 && v <= 1 + 1e-9, `${mode} ${v}`));
      if (mode === 'Bass') assert.ok(a[0] * a[3] * b[0] * b[3] < 1e-9);
    }
  }
});
test('saving and opening gives the same mix; lost files are reported', () => {
  const m = mixOf(150, 146, 154),
    lib = new Map(m.clips.map(c => [c.t.file, c.t]));
  m.tempo = 148;
  m.layout();
  m.slide(1, m.clips[1].s + 8);
  m.trim(2, true, 9);
  m.clips[2].mode = 'Cut';
  m.setSwap(2, 3);
  const doc = JSON.parse(JSON.stringify(m));
  const { mix, missing } = Mix.load(doc, f => lib.get(f));
  assert.deepEqual(mix.toJSON(), m.toJSON());
  assert.equal(missing.length, 0);
  close(mix.total, m.total);
  lib.delete(m.clips[1].t.file);
  const lost = Mix.load(doc, f => lib.get(f));
  assert.equal(lost.missing.length, 1);
  assert.equal(lost.mix.clips.length, 2);
});
test('moving, inserting and removing keep a valid layout', () => {
  const m = mixOf(150, 146, 154);
  assert.equal(m.move(2, -1), 1);
  assert.equal(m.clips[1].t.bpm, 154);
  assert.equal(m.move(0, -1), 0);
  m.add(track(148), 1);
  assert.equal(m.clips[1].t.bpm, 148);
  m.remove(0);
  assert.equal(m.clips[0].s, 0);
  m.clips.slice(1).forEach((c, i) => {
    assert.ok(c.s >= m.clips[i].s);
    assert.equal(m.off32(i + 1), 0);
  });
  while (m.clips.length) m.remove(0);
  assert.equal(m.total, 0);
});
test('moving the 32 grid keeps lines across the whole track', () => {
  const t = track(150);
  shiftGrid(t, 4);
  close(t.phrases[0], 0.5 + 4 * 0.4);
  assert.ok(t.len - t.phrases.at(-1) < 32 * 0.4);
  for (let i = 0; i < 7; i++) shiftGrid(t, 4);
  close(t.phrases[0], 0.5, 0.03);
  shiftGrid(t, -1);
  assert.ok(t.phrases[0] >= 0);
  assert.ok(t.phrases[0] < 32 * 0.4);
});
test('position inside the 32', () => {
  const t = track(150);
  assert.deepEqual(pos32(t, 0.5), { n: 1, b: 0 });
  assert.deepEqual(pos32(t, 0.5 + 33 * 0.4), { n: 2, b: 1 });
  assert.deepEqual(pos32(t, 0.5 - 0.4), { n: 0, b: 31 });
});
test('an analysed grid with a shifted middle still gives ordered marks', () => {
  const t = track(150);
  t.phrases = t.phrases.map((p, i) => (i > 5 ? p + 16 * 0.4 : p)).filter(p => p <= t.len);
  const e = marks(t);
  e.slice(1).forEach((x, i) => assert.ok(x > e[i]));
  assert.ok(ends(t).outP <= t.len);
});
test('a short clip between two others does not break the EQ or the layout', () => {
  const m = mixOf(150, 150, 150);
  m.trim(1, false, m.clips[1].inP + 32 * 0.4);
  assert.ok(m.clips.every(c => Number.isFinite(c.s) && c.ov >= 0));
  for (let x = 0; x < m.total; x += 0.5) m.clips.forEach((_, j) => m.gains(j, x).forEach(v => assert.ok(v >= -1e-9 && v <= 1 + 1e-9)));
});
