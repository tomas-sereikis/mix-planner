import assert from 'node:assert/strict'
import { test } from 'node:test'
import { BeatGrid } from '#domain/BeatGrid'
import { relate } from '#domain/keys'
import { Mix } from '#domain/Mix'
import { USUAL_LEVELS } from '#domain/transitions'
import { Fixtures } from '#unit/Fixtures'

const { mix: mixOf, track, close, withinUnit } = Fixtures

test('key relations follow the Open Key wheel', () => {
  assert.equal(relate('8m', '8m'), 0)
  assert.equal(relate('12m', '1m'), 1)
  assert.equal(relate('1m', '12m'), 1)
  assert.equal(relate('8m', '8d'), 1)
  assert.equal(relate('8m', '10m'), 2)
  assert.equal(relate('8m', '6m'), 5)
  assert.equal(relate('8m', '9d'), 4)
  assert.equal(relate('8m', '3m'), 3)
  assert.equal(relate('8m', '12m'), 9)
  assert.equal(relate('', '8m'), 9)
})
test('a slower track is sped up to the master tempo', () => {
  const m = mixOf(150, 146)
  close(m.rate(m.clips[1].track), 150 / 146)
  close(m.clips[1].end - m.clips[1].start, (12 * 32 * 60) / 150)
})
test('beats and 32s of different tempos fall together', () => {
  const m = mixOf(150, 146, 154)
  for (const j of [1, 2]) {
    assert.equal(m.offBy(j), 0)
    const [a, b] = [m.clips[j - 1], m.clips[j]]
    const A = new BeatGrid(a.track).phrases.map((l) => m.toMix(a, l)),
      first = m.toMix(b, new BeatGrid(b.track).phrases[0])
    assert.ok(A.some((x) => Math.abs(x - first) < 1e-6))
  }
})
test('sliding steps by 4 beats, with Shift the 32s meet', () => {
  const m = mixOf(150, 146),
    s = m.clips[1].start,
    beat = 0.4
  m.slide(1, s + 7 * beat)
  close(m.clips[1].start, s + 8 * beat)
  assert.equal(m.offBy(1), 8)
  m.slide(1, s + 4.4 * beat)
  close(m.clips[1].start, s + 4 * beat)
  assert.equal(m.offBy(1), 4)
  m.slide(1, s + 27 * beat, true)
  close(m.clips[1].start, s + 32 * beat)
  assert.equal(m.offBy(1), 0)
  m.slide(1, s)
  assert.equal(m.offBy(1), 0)
})
test('trimming snaps to 4 beats, keeps 32 beats at least and never passes the end of the file', () => {
  const m = mixOf(150),
    c = m.clips[0],
    b = 0.4
  m.trim(0, { edge: 'start', to: 0.5 + 5 * b })
  close(c.in, 0.5 + 4 * b)
  m.trim(0, { edge: 'start', to: 1e6 })
  assert.ok(c.out - c.in >= 32 * b - 1e-6)
  m.trim(0, { edge: 'end', to: 1e6 })
  assert.ok(c.out <= c.track.len + 0.021)
  assert.ok(c.trimmed)
})
test('cutting at the playhead takes the right track, stays within 2 beats and keeps the 32s together', () => {
  for (let k = 0; k < 40; k++) {
    const m = mixOf(150, 146, 154),
      x = m.clips[1].start + m.overlapSeconds(m.clips[1]) + 3 + k * 0.4, // the second track alone
      there = m.clips[1].in + (x - m.clips[1].start) * m.rate(m.clips[1].track)
    const left = k % 2 === 0
    assert.equal(m.cut(left ? 'start' : 'end', x), 1)
    assert.ok(Math.abs((left ? m.clips[1].in : m.clips[1].out) - there) <= 2.01 * (60 / 146))
    for (const j of [1, 2])
      assert.ok(m.clips[j].overlap > 0 && m.offBy(j) === 0, `cut ${k}, transition ${j}: off ${m.offBy(j)}`)
  }
})
test('trimming leaves the other tracks and the sound where they are', () => {
  const m = mixOf(150, 146, 154)
  const [first, second, third] = m.clips
  const starts = (): number[] => m.clips.map((c) => c.start)
  const placed = starts()
  const swapAt = second.start + second.swap * m.overlapSeconds(second)
  m.trim(0, { edge: 'end', to: first.out - 16 * 0.4 })
  for (const [i, start] of starts().entries()) close(start, placed[i])
  assert.equal(second.overlap, 28)
  close(second.start + second.swap * m.overlapSeconds(second), swapAt, 0.05)
  assert.equal(m.offBy(1), 0)

  const heard = m.toTrack(second, 100)
  m.trim(1, { edge: 'start', to: second.in + (32 * 60) / 146 })
  close(second.start, placed[1] + 32 * 0.4)
  close(m.toTrack(second, 100), heard)
  close(third.start, placed[2])
  assert.equal(second.overlap, 20)

  m.trim(0, { edge: 'end', to: first.out - 40 })
  close(second.start, first.end) // no silence: the next one comes along
})
test('a drag back to where it began changes nothing', () => {
  const m = mixOf(150, 146, 154)
  const was = JSON.stringify(m)
  const restore = m.remember()
  m.trim(0, { edge: 'end', to: 40 })
  m.slide(2, 10)
  restore()
  assert.equal(JSON.stringify(m), was)
})
test('in a transition the start is cut from the incoming track and the end from the outgoing one', () => {
  const x = (m: Mix) => m.clips[1].start + m.overlapSeconds(m.clips[1]) / 2
  let m = mixOf(150, 150)
  assert.equal(m.cut('start', x(m)), 1)
  m = mixOf(150, 150)
  assert.equal(m.cut('end', x(m)), 0)
})
test('a track cut short shares its length between both transitions, on the 32', () => {
  for (let k = 0; k < 24; k++) {
    const m = mixOf(150, 146, 154),
      c = m.clips[1]
    m.cut('start', c.start + m.overlapSeconds(c) + 3 + k * 0.4)
    m.cut('end', c.start + (56 + k / 2) * m.bar)
    assert.ok(m.clips[2].start >= m.clips[0].end - 1e-6)
    for (const j of [1, 2])
      assert.ok(m.clips[j].overlap >= 16 && m.offBy(j) === 0, `${k}: ${m.clips[j].overlap} bars, off ${m.offBy(j)}`)
  }
})
test('cuts keep the 32s together also in a track with a short phrase', () => {
  for (let k = 0; k < 60; k++) {
    const m = mixOf(150, 150, 150),
      c = m.clips[1],
      b = 0.4
    c.track.phrases = c.grid.phrases.map((x, i) => (i > 7 ? x - 24 * b : x))
    m.regrid(c.track)
    m.settle(1, m.transitionsOf(1))
    const were = [1, 2].map((j) => m.offBy(j) === 0)
    const j = m.cut(k % 2 === 0 ? 'start' : 'end', c.start + (c.end - c.start) * (0.3 + (k % 20) * 0.02))
    assert.ok(j >= 0) // 0: an end cut inside the first transition
    for (const q of [1, 2]) if (were[q - 1]) assert.equal(m.offBy(q), 0, `cut ${k}, transition ${q}`)
  }
})
test('a cut that would leave less than 32 beats changes nothing', () => {
  const m = mixOf(150),
    was = JSON.stringify(m)
  assert.equal(m.cut('end', 4), -1)
  assert.equal(m.cut('start', m.total - 4), -1)
  assert.equal(new Mix().cut('start', 0), -1)
  assert.equal(JSON.stringify(m), was)
})
test('a transition moved off the 32 on purpose is left as it is by a cut', () => {
  const m = mixOf(150, 150)
  m.slide(1, m.clips[1].start + 1.6)
  const ov = m.clips[1].overlap
  m.cut('start', m.clips[1].end - 30)
  assert.equal(m.clips[1].overlap, Math.min(ov, Math.floor((m.clips[1].end - m.clips[1].start) / m.bar + 1e-6)))
})
test('changing the tempo keeps every transition in bars', () => {
  const m = mixOf(150, 146, 154),
    before = m.clips.map((c) => c.start / m.bar)
  m.tempo = 140
  m.layout()
  for (const [i, c] of m.clips.entries()) close(c.start / m.bar, before[i])
})
test('never both basses at once, and gains stay within 0..1, at any volumes', () => {
  const m = mixOf(150, 146)
  const levels = [0, 0.4, 0.8, 1]
  for (const inLevel of levels)
    for (const outLevel of levels)
      for (const swap of [0, 0.5, 1]) {
        m.clips[1].swap = swap
        Object.assign(m.clips[1].levels.volume, { inLevel, outLevel })
        for (let i = 0; i <= 200; i++) {
          const [a, b] = [m.gains(0, (i / 200) * m.total), m.gains(1, (i / 200) * m.total)]
          withinUnit([...a, ...b])
          assert.ok(a[0] * a[3] * b[0] * b[3] < 1e-9)
        }
      }
})
test('MIX IN rises to its volume and is full from the drop; MIX OUT falls to its volume and then to nothing', () => {
  const m = mixOf(150, 150)
  const clip = m.clips[1]
  Object.assign(clip.levels.volume, { inLevel: 0.8, outLevel: 0.4 })
  const at = (share: number): number => clip.start + share * m.overlapSeconds(clip)
  const volumes = (share: number): number[] => [m.gains(0, at(share))[3], m.gains(1, at(share))[3]]
  const expected: [number, number, number][] = [
    [0, 1, 0],
    [0.25, 1, 0.4],
    [0.4999, 1, 0.8],
    [0.5, 0.4, 1],
    [0.75, 0.2, 1],
    [0.9999, 0, 1],
  ]
  for (const [share, out, into] of expected) {
    const [a, b] = volumes(share)
    close(a, out, 1e-3)
    close(b, into, 1e-3)
  }
})
test('saving and opening gives the same mix; lost files are reported', () => {
  const m = mixOf(150, 146, 154),
    lib = new Map(m.clips.map((c) => [c.track.file, c.track]))
  m.tempo = 148
  m.layout()
  m.slide(1, m.clips[1].start + 8)
  m.trim(2, { edge: 'start', to: 9 })
  Object.assign(m.clips[2].levels.high, { inFrom: 0.4, outTo: 0.6 })
  Object.assign(m.clips[2].levels.volume, { inFrom: 0.2, inLevel: 0.8, outLevel: 0.4, outTo: 0.1 })
  m.setSwap(2, 3)
  const doc = JSON.parse(JSON.stringify(m))
  const { mix, missing } = Mix.load(doc, (f) => lib.get(f))
  assert.deepEqual(mix.toJSON(), m.toJSON())
  assert.equal(missing.length, 0)
  close(mix.total, m.total)
  lib.delete(m.clips[1].track.file)
  const lost = Mix.load(doc, (f) => lib.get(f))
  assert.equal(lost.missing.length, 1)
  assert.equal(lost.mix.clips.length, 2)
})
test('MIX IN can start at any volume, with or without one at the drop', () => {
  const m = mixOf(150, 150)
  const clip = m.clips[1]
  const at = (share: number): number => m.gains(1, clip.start + share * m.overlapSeconds(clip))[3]
  Object.assign(clip.levels.volume, { inFrom: 0.3, inLevel: 0.7 })
  for (const [share, volume] of [
    [0, 0.3],
    [0.25, 0.5],
    [0.4999, 0.7],
    [0.5, 1],
  ])
    close(at(share), volume, 1e-3)
  clip.levels.volume.inLevel = 1
  close(at(0.25), 0.65, 1e-3)
  close(at(0.4999), 1, 1e-3)
})
test('MIX OUT can end at any volume, with or without one at the drop', () => {
  const m = mixOf(150, 150)
  const clip = m.clips[1]
  const at = (share: number): number => m.gains(0, clip.start + share * m.overlapSeconds(clip))[3]
  Object.assign(clip.levels.volume, { outLevel: 0.7, outTo: 0.3 })
  for (const [share, volume] of [
    [0.4999, 1],
    [0.5, 0.7],
    [0.75, 0.5],
    [0.9999, 0.3],
  ])
    close(at(share), volume, 1e-3)
  clip.levels.volume.outLevel = 1
  close(at(0.75), 0.65, 1e-3)
})
test('volumes run in straight lines, with no bends of their own between the handles', () => {
  const m = mixOf(150, 150)
  const clip = m.clips[1]
  const volume = (j: number, share: number): number => m.gains(j, clip.start + share * m.overlapSeconds(clip))[3]
  for (let share = 0.01; share < 0.49; share += 0.01) close(volume(1, share), share * 2)
  for (let share = 0.51; share < 0.99; share += 0.01) close(volume(0, share), 2 - share * 2)
})
test('mid and high are full unless they are set; each band has its own line', () => {
  const m = mixOf(150, 150)
  const clip = m.clips[1]
  const at = (j: number, share: number): readonly number[] => m.gains(j, clip.start + share * m.overlapSeconds(clip))
  for (const share of [0.01, 0.3, 0.49]) {
    assert.deepEqual(at(0, share), [1, 1, 1, 1])
    assert.deepEqual(at(1, share).slice(0, 3), [0, 1, 1])
  }
  for (const share of [0.51, 0.8, 0.99]) {
    assert.deepEqual(at(0, share).slice(0, 3), [0, 1, 1])
    assert.deepEqual(at(1, share), [1, 1, 1, 1])
  }
  Object.assign(clip.levels.high, { inFrom: 0.2, inLevel: 0.6 })
  clip.levels.low.outLevel = 0.5
  close(at(1, 0.25)[2], 0.4)
  close(at(1, 0.25)[1], 1)
  close(at(0, 0.75)[0], 0.25)
})
test('a mix saved before there were volumes opens with the usual ones', () => {
  const m = mixOf(150, 150)
  const { clips } = m.toJSON()
  const old = clips.map(({ inFrom: _from, inLevel: _in, outLevel: _out, outTo: _to, eq: _eq, ...c }) => ({
    ...c,
    mode: 'Cut',
  }))
  const { mix } = Mix.load({ clips: old }, () => m.clips[0].track)
  assert.deepEqual(mix.clips[1].levels, USUAL_LEVELS)
  assert.equal(mix.clips[1].overlap, 32)
})
test('moving, inserting and removing keep a valid layout', () => {
  const m = mixOf(150, 146, 154)
  assert.equal(m.move(2, -1), 1)
  assert.equal(m.clips[1].track.bpm, 154)
  assert.equal(m.move(0, -1), 0)
  m.add(track(148), 1)
  assert.equal(m.clips[1].track.bpm, 148)
  m.remove(0)
  assert.equal(m.clips[0].start, 0)
  m.clips.slice(1).forEach((c, i) => {
    assert.ok(c.start >= m.clips[i].start)
    assert.equal(m.offBy(i + 1), 0)
  })
  while (m.clips.length) m.remove(0)
  assert.equal(m.total, 0)
})
test('moving the 32 grid keeps lines across the whole track', () => {
  const t = track(150)
  new BeatGrid(t).shift(4)
  close(new BeatGrid(t).phrases[0], 0.5 + 4 * 0.4)
  assert.ok(t.len - new BeatGrid(t).phrases.at(-1)! < 32 * 0.4)
  for (let i = 0; i < 7; i++) new BeatGrid(t).shift(4)
  close(new BeatGrid(t).phrases[0], 0.5, 0.03)
  new BeatGrid(t).shift(-1)
  assert.ok(new BeatGrid(t).phrases[0] >= 0)
  assert.ok(new BeatGrid(t).phrases[0] < 32 * 0.4)
})
test('position inside the 32', () => {
  const t = track(150)
  assert.deepEqual(new BeatGrid(t).position(0.5), { phrase: 1, beat: 0 })
  assert.deepEqual(new BeatGrid(t).position(0.5 + 33 * 0.4), { phrase: 2, beat: 1 })
  assert.deepEqual(new BeatGrid(t).position(0.5 - 0.4), { phrase: 0, beat: 31 })
})
test('a track cut at its start can be moved anywhere over the one before it, whose end then makes room', () => {
  for (const cut of [4, 20, 60, 100]) {
    const m = mixOf(150, 146),
      [first, second] = m.clips,
      end = first.out
    m.trim(1, { edge: 'start', to: second.in + cut })
    m.slide(1, first.start + 30.2 * 0.4)
    close(second.start, first.start + 32 * 0.4, 4 * 0.4)
    assert.ok(first.end <= second.end + 1e-6 && second.overlap > 0)
    assert.equal(first.out < end, cut > 10, 'cut only when it is in the way')
  }
  const m = mixOf(150, 150),
    { out } = m.clips[0]
  m.slide(1, m.clips[1].start - 20)
  close(m.clips[0].out, out) // while there is room nothing is cut
})
test('an analysed grid with a shifted middle still gives ordered marks', () => {
  const t = track(150)
  t.phrases = new BeatGrid(t).phrases.map((p, i) => (i > 5 ? p + 16 * 0.4 : p)).filter((p) => p <= t.len)
  const e = new BeatGrid(t).lines()
  for (const [i, x] of e.slice(1).entries()) assert.ok(x > e[i])
  assert.ok(new BeatGrid(t).whole.out <= t.len)
})
test('a short clip between two others does not break the EQ or the layout', () => {
  const m = mixOf(150, 150, 150)
  m.trim(1, { edge: 'end', to: m.clips[1].in + 32 * 0.4 })
  assert.ok(m.clips.every((c) => Number.isFinite(c.start) && c.overlap >= 0))
  for (let x = 0; x < m.total; x += 0.5) for (const j of m.clips.keys()) withinUnit(m.gains(j, x))
})
