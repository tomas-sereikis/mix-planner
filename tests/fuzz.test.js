// Thousands of random edits: whatever is done, the mix must stay on the grid and in one piece
import test from 'node:test';
import assert from 'node:assert/strict';
import { Mix, MODES, marks, near, phrases, shiftGrid } from '../ui/model.js';

function random(seed) {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

for (let seed = 1; seed <= 12; seed++) {
  test(`random editing, run ${seed}`, () => {
    const rnd = random(seed),
      pick = n => Math.floor(rnd() * n);
    const lib = Array.from({ length: 12 }, (_, i) => {
      const bpm = [126, 128, 138, 145.5, 149.97, 150, 155][pick(7)],
        b = 60 / bpm,
        grid = rnd() * 4 * b,
        len = 120 + rnd() * 300,
        P = [];
      for (let x = grid + pick(8) * 4 * b; x <= len; x += (rnd() < 0.1 ? 48 : 32) * b) P.push(x);
      return { file: `f${i}`, title: `T${i}`, bpm, grid, len, phrases: P, key: `${1 + pick(12)}m` };
    });
    const mix = new Mix(),
      find = f => lib.find(t => t.file === f);
    for (let i = 0; i < 400; i++) {
      const n = mix.clips.length,
        j = pick(n),
        big = rnd() < 0.3;
      const edits = [
        () => mix.add(lib[pick(12)], pick(n + 1)),
        () => n > 6 && mix.remove(j),
        () => n && mix.move(j, rnd() < 0.5 ? -1 : 1),
        () => j && mix.slide(j, mix.clips[j].s + (rnd() - 0.5) * 60, big),
        () => n && mix.trim(j, rnd() < 0.5, rnd() * mix.clips[j].t.len, big),
        () => n && mix.cut(rnd() < 0.5, rnd() * mix.total),
        () => j && mix.setSwap(j, rnd() * mix.len(mix.clips[j]), big),
        () => j && mix.setOverlap(j, [4, 8, 16, 32, 64][pick(5)]),
        () => {
          mix.tempo = rnd() < 0.3 ? null : 120 + pick(80) / 2;
          mix.layout();
        },
        () => {
          if (n) {
            shiftGrid(mix.clips[j].t, [-4, -1, 1, 4][pick(4)]);
            mix.regrid(mix.clips[j].t);
          }
        },
        () => {
          if (j) mix.clips[j].mode = Object.keys(MODES)[pick(3)];
        },
      ];
      edits[pick(edits.length)]();
      mix.clips.forEach((c, k) => {
        const at = `seed ${seed} step ${i} clip ${k}`,
          p = mix.clips[k - 1];
        assert.ok([c.s, c.e, c.inP, c.outP, c.swap].every(Number.isFinite), at);
        assert.ok(c.inP >= 0 && c.outP <= c.t.len + 0.03 && c.outP > c.inP, `${at}: ${c.inP}..${c.outP} of ${c.t.len}`);
        assert.ok(c.ov >= 0 && Number.isInteger(c.ov) && c.swap >= 0 && c.swap <= 1, at);
        if (p) assert.ok(c.s >= p.s - 1e-6 && c.s <= p.e + 1e-6 && Math.abs(p.e - c.s - c.ov * mix.bar) < 1e-6, at);
        if (k > 1) assert.ok(c.s >= mix.clips[k - 2].e - 1e-6, `${at}: three tracks at once`);
        const P = phrases(c.t),
          M = marks(c.t);
        assert.ok(P.every((x, q) => !q || x > P[q - 1]) && M.every((x, q) => !q || x > M[q - 1]), at);
        assert.ok(
          P.every(l => Math.abs(near(M, l) - l) < 1e-6),
          `${at}: a 32 line is not a drag target`,
        );
      });
      if (i % 40 === 0 && mix.clips.length) {
        for (let q = 0; q < 40; q++) {
          const x = rnd() * mix.total;
          mix.clips.forEach((_, k) => mix.gains(k, x).forEach(v => assert.ok(v >= -1e-9 && v <= 1 + 1e-9)));
        }
        const copy = Mix.load(JSON.parse(JSON.stringify(mix)), find).mix;
        assert.ok(Math.abs(copy.total - mix.total) < 1e-6 && copy.clips.length === mix.clips.length);
      }
    }
  });
}
