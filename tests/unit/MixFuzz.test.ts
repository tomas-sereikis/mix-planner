// Thousands of random edits: whatever is done, the mix must stay on the grid and in one piece

import assert from 'node:assert/strict'
import { test } from 'node:test'
import { BeatGrid } from '#domain/BeatGrid'
import { Mix } from '#domain/Mix'
import { nearest } from '#domain/math'
import { BANDS } from '#domain/transitions'
import { Fixtures } from '#unit/Fixtures'

function random(seed: number): () => number {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0
    return seed / 2 ** 32
  }
}

for (let seed = 1; seed <= 12; seed++) {
  test(`random editing, run ${seed}`, () => {
    const rnd = random(seed),
      pick = (n: number) => Math.floor(rnd() * n)
    const lib = Array.from({ length: 12 }, (_, i) => {
      const bpm = [126, 128, 138, 145.5, 149.97, 150, 155][pick(7)],
        b = 60 / bpm,
        grid = rnd() * 4 * b,
        len = 120 + rnd() * 300,
        P: number[] = []
      for (let x = grid + pick(8) * 4 * b; x <= len; x += (rnd() < 0.1 ? 48 : 32) * b) P.push(x)
      return Fixtures.track(bpm, { file: `f${i}`, title: `T${i}`, grid, len, phrases: P, key: `${1 + pick(12)}m` })
    })
    const level = (): number => pick(5) / 4
    const mix = new Mix(),
      find = (f: string) => lib.find((t) => t.file === f)
    for (let i = 0; i < 400; i++) {
      const n = mix.clips.length,
        j = pick(n),
        big = rnd() < 0.3
      const edits = [
        () => mix.add(lib[pick(12)], pick(n + 1)),
        () => n > 6 && mix.remove(j),
        () => n && mix.move(j, rnd() < 0.5 ? -1 : 1),
        () => j && mix.slide(j, mix.clips[j].start + (rnd() - 0.5) * 60, big),
        () =>
          n && mix.trim(j, { edge: rnd() < 0.5 ? 'start' : 'end', to: rnd() * mix.clips[j].track.len, coarse: big }),
        () => n && mix.cut(rnd() < 0.5 ? 'start' : 'end', rnd() * mix.total),
        () => j && mix.setSwap(j, rnd() * mix.overlapSeconds(mix.clips[j]), big),
        () => j && mix.setOverlap(j, [4, 8, 16, 32, 64][pick(5)]),
        () => {
          mix.tempo = rnd() < 0.3 ? null : 120 + pick(80) / 2
          mix.layout()
        },
        () => {
          if (n) {
            new BeatGrid(mix.clips[j].track).shift([-4, -1, 1, 4][pick(4)])
            mix.regrid(mix.clips[j].track)
          }
        },
        () => {
          if (j)
            Object.assign(mix.clips[j].levels[BANDS[pick(4)]], {
              inFrom: level(),
              inLevel: level(),
              outLevel: level(),
              outTo: level(),
            })
        },
      ]
      edits[pick(edits.length)]()
      mix.clips.forEach((c, k) => {
        const at = `seed ${seed} step ${i} clip ${k}`,
          p = mix.clips[k - 1]
        assert.ok([c.start, c.end, c.in, c.out, c.swap].every(Number.isFinite), at)
        assert.ok(
          c.in >= 0 && c.out <= c.track.len + 0.03 && c.out > c.in,
          `${at}: ${c.in}..${c.out} of ${c.track.len}`
        )
        assert.ok(c.overlap >= 0 && Number.isInteger(c.overlap) && c.swap >= 0 && c.swap <= 1, at)
        if (p)
          assert.ok(
            c.start >= p.start - 1e-6 &&
              c.start <= p.end + 1e-6 &&
              Math.abs(p.end - c.start - c.overlap * mix.bar) < 1e-6,
            at
          )
        if (k > 1) assert.ok(c.start >= mix.clips[k - 2].end - 1e-6, `${at}: three tracks at once`)
        const P = new BeatGrid(c.track).phrases,
          M = new BeatGrid(c.track).lines()
        assert.ok(P.every((x, q) => !q || x > P[q - 1]) && M.every((x, q) => !q || x > M[q - 1]), at)
        assert.ok(
          P.every((l) => Math.abs(nearest(M, l) - l) < 1e-6),
          `${at}: a 32 line is not a drag target`
        )
      })
      if (i % 40 === 0 && mix.clips.length) {
        for (let q = 0; q < 40; q++) {
          const x = rnd() * mix.total
          for (const k of mix.clips.keys()) Fixtures.withinUnit(mix.gains(k, x))
        }
        const copy = Mix.load(JSON.parse(JSON.stringify(mix)), find).mix
        assert.ok(Math.abs(copy.total - mix.total) < 1e-6 && copy.clips.length === mix.clips.length)
      }
    }
  })
}
