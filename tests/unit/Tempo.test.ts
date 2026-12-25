import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Mix } from '#domain/Mix'
import { SpeedCurve } from '#domain/SpeedCurve'
import { Fixtures } from '#unit/Fixtures'

const { mix: mixOf, close } = Fixtures

test('time and place are each other the other way round, over ramps and jumps', () => {
  const curve = new SpeedCurve([
    { x: 10, speed: 1 },
    { x: 20, speed: 1.2 },
    { x: 20, speed: 0.9 },
    { x: 40, speed: 0.9 },
    { x: 50, speed: 1.1 },
  ])
  for (let x = -2; x < 60; x += 0.1) close(curve.placeAt(curve.timeOf(x)), x)
  close(curve.timeOf(0), 0)
  let sum = 0
  for (let x = 10.0005; x < 20; x += 0.001) sum += 0.001 / curve.speedAt(x)
  close(curve.timeOf(20) - curve.timeOf(10), sum, 1e-4)
  assert.equal(String(curve), '10:1,20:1.2,20:0.9,40:0.9,50:1.1')
  assert.equal(String(new SpeedCurve([{ x: 3, speed: 1.5 }])), '1.5')
})
test('without points the clock is the mix itself', () => {
  const m = mixOf(150, 146)
  close(m.toClock(100), 100)
  close(m.fromClock(100), 100)
  assert.equal(m.bpmAt(50), 150)
  assert.equal(Number(String(m.speedOf(m.clips[1]))), 150 / 146)
})
test('a point that is added changes nothing until it is moved', () => {
  const m = mixOf(150, 146)
  const point = m.addTempo(60.1)
  assert.ok(point)
  close(m.bpmAt(200), 150)
  close(m.toClock(200), 200)
  m.setTempo(point, { second: point.second, bpm: 120 })
  close(m.bpmAt(point.second), 120)
  close(m.bpmAt(point.second / 2), 135)
  close(m.bpmAt(m.total), 120)
  assert.ok(m.toClock(m.total) > m.total)
  // Beats stay where they are in the mix: nothing else moves
  assert.equal(m.offBy(1), 0)
  m.removeTempo(point)
  assert.equal(m.tempoPoints.length, 0)
  close(m.toClock(200), 200)
})
test('at any moment both tracks of a transition run at the master tempo', () => {
  const m = mixOf(150, 146)
  const [first, second] = m.clips
  for (const [part, bpm] of [
    [0.2, 150],
    [0.5, 138],
    [0.9, 142],
  ]) {
    const point = m.addTempo(second.start + part * m.overlapSeconds(second))
    assert.ok(point)
    m.setTempo(point, { second: point.second, bpm })
  }
  for (let x = second.start; x < first.end; x += 0.7)
    for (const clip of m.clips) close(m.speedOf(clip).speedAt(m.toTrack(clip, x)) * clip.track.bpm, m.bpmAt(x), 1e-6)
})
test('a tempo point goes along with its track, and comes back from a file', () => {
  const m = mixOf(150, 150, 150)
  const point = m.addTempo(m.clips[1].start + 80)
  assert.ok(point && point.clip === m.clips[1])
  m.setTempo(point, { second: point.second, bpm: 140 })
  const { at } = point.point
  m.slide(1, m.clips[1].start - 12.8)
  close(m.tempoPoints[0].second, m.toMix(m.clips[1], at))
  const { mix } = Mix.load(JSON.parse(JSON.stringify(m)), () => m.clips[0].track)
  assert.deepEqual(mix.toJSON(), m.toJSON())
  close(mix.bpmAt(mix.total), 140)
  m.trim(1, { edge: 'start', to: at + 20 })
  assert.equal(m.tempoPoints.length, 0, 'cut away with its part of the track')
  m.remove(1)
  close(m.bpmAt(m.total), 150)
})
test('the tempo at the start is a point like the others, held at the start', () => {
  const m = mixOf(150, 150)
  const start = m.addTempo(0)
  assert.ok(start)
  m.setTempo(start, { second: 40, bpm: 128 })
  close(start.point.at, m.clips[0].in)
  close(m.bpmAt(0), 128)
  close(m.bpmAt(m.total), 128)
  close(m.toClock(m.total), (m.total * 150) / 128, 1e-6)
  assert.equal(m.bpm, 150)
})
