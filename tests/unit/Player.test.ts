import assert from 'node:assert/strict'
import { afterEach, beforeEach, mock, test } from 'node:test'
import { Audition } from '#audio/Audition'
import { Player } from '#audio/Player'
import { SoundCard } from '#audio/SoundCard'
import { Mix } from '#domain/Mix'
import type { PlayableTrack } from '#domain/Track'
import { Api } from '#services/Api'
import { FakeRust } from '#unit/FakeRust'
import { Fixtures } from '#unit/Fixtures'

const track = (bpm: number, i: number): PlayableTrack =>
  Fixtures.track(bpm, { file: `t${i}`, title: `T${i}`, len: FakeRust.LENGTH })
const mixOf = (...tempos: number[]): Mix => {
  const mix = new Mix()
  for (const [i, bpm] of tempos.entries()) mix.add(track(bpm, i))
  return mix
}
const settle = async (): Promise<void> => {
  for (let i = 0; i < 30; i++) await Promise.resolve()
}
let rust: FakeRust
let player: Player
let audition: Audition
let states: string[]
let errors: string[]

beforeEach(() => {
  mock.timers.enable({ apis: ['setTimeout'] })
  rust = new FakeRust()
  rust.install()
  errors = []
  states = []
  const card = new SoundCard(new Api()),
    onError = (e: Error): void => {
      errors.push(e.message)
    }
  player = new Player(card, {
    onState: () => states.push(player.playing ? 'playing' : player.loading ? 'loading' : 'still'),
    onError,
  })
  audition = new Audition(card, { onState: () => undefined, onError })
})
afterEach(() => mock.timers.reset())
const advance = async (seconds: number): Promise<void> => {
  rust.now += seconds
  mock.timers.tick(500)
  await settle()
  mock.timers.tick(0)
  await settle()
}

test('the score says where every track lies, at the master tempo in its own key', async () => {
  const mix = mixOf(150, 146),
    [first, second] = mix.clips
  await player.play(mix, 20)
  const [{ parts, start }] = rust.of('play')
  assert.deepEqual(start, { second: 20 })
  assert.deepEqual(
    parts.map((p) => [p.file, p.at]),
    [
      ['t0', 0],
      ['t1', second.start],
    ]
  )
  Fixtures.close(Number(parts[1].speed), 150 / 146)
  Fixtures.close(parts[1].from, (second.in * 146) / 150)
  Fixtures.close((parts[0].to ?? 0) - parts[0].from, first.end)
})
test('the fades of a transition are lines between its corners, with jumps where the bass changes over', async () => {
  const mix = mixOf(150, 150, 150),
    [, second, third] = mix.clips
  second.levels.volume.inLevel = 0.6
  await player.play(mix, 0)
  const [first, middle] = rust.of('play')[0].parts,
    swapAt = second.start + second.swap * mix.overlapSeconds(second),
    at = (part: typeof first, second: number): number[][] =>
      part.fades
        .filter((f) => Math.abs(f[0] - second) < 1e-6)
        .map((f) => f.slice(1).map((v) => Math.round(v * 1e4) / 1e4))
  assert.deepEqual(at(middle, second.start), [[0, 1, 1, 0]])
  assert.deepEqual(at(middle, swapAt), [
    [0, 1, 1, 0.6],
    [1, 1, 1, 1],
  ])
  assert.deepEqual(at(middle, third.end), [])
  assert.deepEqual(at(first, swapAt), [
    [1, 1, 1, 1],
    [0, 1, 1, 1],
  ])
  assert.deepEqual(at(first, mix.clips[0].end), [[0, 1, 1, 0]])
  assert.deepEqual(
    first.fades,
    first.fades.toSorted((a, b) => a[0] - b[0])
  )
})
test('the playhead runs between two looks and does not tremble', async () => {
  await player.play(mixOf(150), 20)
  assert.deepEqual(states, ['loading', 'playing'])
  rust.now += 0.25
  Fixtures.close(player.position, 20.25)
  rust.second += 0.004
  await advance(0.25)
  Fixtures.close(player.position, 20.5)
  // The sound card stood still for a while
  rust.second -= 1
  await advance(0.5)
  Fixtures.close(player.position, 20.004)
})
test('stops by itself at the end of the mix', async () => {
  const mix = mixOf(150)
  await player.play(mix, mix.total - 2)
  await advance(3)
  assert.ok(!player.active)
  assert.deepEqual(states, ['loading', 'playing', 'still'])
})
test('stopping while loading never shows it playing', async () => {
  rust.release = () => undefined
  const playing = player.play(mixOf(150), 0)
  player.stop()
  const { release } = rust
  rust.release = null
  release()
  await playing
  assert.ok(!player.active)
  const [play, stop] = rust.asked
  assert.ok(stop.what === 'stop' && stop.turn > play.turn, 'the newer request holds')
})
test('of two quick starts the later one holds', async () => {
  const mix = mixOf(150)
  await Promise.all([player.play(mix, 0), player.play(mix, 30)])
  assert.ok(player.playing)
  Fixtures.close(player.position, 30)
})
test('a file that cannot be read is reported and can be tried again', async () => {
  rust.broken = true
  await player.play(mixOf(150), 0)
  assert.deepEqual(errors, ['gone'])
  assert.ok(!player.active)
  rust.broken = false
  await player.play(mixOf(150), 0)
  assert.ok(player.playing)
  rust.error = 'the next one is broken'
  await advance(0.5)
  assert.equal(errors.at(-1), 'the next one is broken')
  assert.ok(player.playing, 'what can be played goes on')
})
test('while a level is dragged only the newest score is sent', async () => {
  const mix = mixOf(150, 150)
  await player.play(mix, mix.clips[1].start + 5)
  for (const level of [0.9, 0.5, 0.3]) {
    mix.clips[1].levels.volume.inLevel = level
    player.redraw(mix)
  }
  await advance(0.1)
  const sent = rust.of('change')
  assert.equal(sent.length, 1)
  assert.ok(sent[0].parts[1].fades.some((f) => Math.abs(f[4] - 0.3) < 1e-4))
})
test('tracks are made ready beforehand, but not while something plays', async () => {
  const mix = mixOf(150, 146)
  player.warm(mix, [mix.clips[1]])
  assert.deepEqual(rust.of('warm')[0].parts, player.partsOf(mix).slice(1))
  await player.play(mix, 0)
  player.warm(mix, mix.clips)
  assert.equal(rust.of('warm').length, 1)
})
test('while the mix is edited the playhead stays with the sound', async () => {
  const mix = mixOf(150, 150, 150),
    [first, second] = mix.clips
  await player.play(mix, 60)
  // Cut before Rust knows: the same place of the track is now earlier in the mix
  const heard = mix.toTrack(first, player.position)
  mix.trim(0, { edge: 'start', to: first.in + 20 })
  Fixtures.close(mix.toTrack(first, player.position), heard)
  rust.second = player.position
  await player.update(mix)
  Fixtures.close(mix.toTrack(first, player.position), heard)
  Fixtures.close(rust.of('change')[0].parts[1].at, second.start)
})
test('undo gives new clips, and the playhead goes over to them', async () => {
  const mix = mixOf(150, 150)
  const tracks = new Map(mix.clips.map((c) => [c.track.file, c.track]))
  await player.play(mix, 20)
  const { mix: restored } = Mix.load(JSON.parse(JSON.stringify(mix)), (file) => tracks.get(file))
  rust.release = () => undefined
  const updating = player.update(restored)
  Fixtures.close(player.position, 20)
  rust.release()
  await updating
  Fixtures.close(player.position, 20)
})
test('removing the track being heard goes on with what is left', async () => {
  const mix = mixOf(150, 150)
  await player.play(mix, 20)
  mix.remove(0)
  Fixtures.close(player.position, 20)
  await player.update(mix)
  assert.ok(player.playing)
  mix.remove(0)
  await player.update(mix)
  assert.ok(!player.playing)
  assert.equal(rust.of('stop').length, 1)
})
test('where the tempo changes, both tracks get the same curve and the playhead runs with the beat', async () => {
  const mix = mixOf(150, 146),
    [, second] = mix.clips
  mix.addTempo(second.start - 20)
  const later = mix.addTempo(second.start + 30)
  assert.ok(later)
  mix.setTempo(later, { second: later.second, bpm: 130 })
  await player.play(mix, second.start - 30)
  for (const seconds of [1, 25, 30]) {
    const before = player.position
    rust.now += seconds
    Fixtures.close(mix.toClock(player.position) - mix.toClock(before), seconds, 1e-6)
  }
  for (const { speed } of rust.of('play')[0].parts) assert.ok(speed.includes(':'), speed)
})
test('quick listening takes over from the mix, jumps, and stops', async () => {
  await player.play(mixOf(150), 0)
  player.stop()
  const heard = track(140, 9)
  await audition.play(heard)
  assert.ok(audition.playing && !player.active)
  Fixtures.close(audition.position, 66)
  assert.equal(audition.length, FakeRust.LENGTH)
  await audition.play(heard, 0.5)
  Fixtures.close(audition.position, 100)
  // The mix takes over: stopping what no longer sounds must not stop it
  const playing = player.play(mixOf(150), 10)
  audition.stop()
  await playing
  assert.ok(player.playing && !audition.track)
  assert.equal(rust.of('stop').length, 1)
})
