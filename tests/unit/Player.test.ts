import assert from 'node:assert/strict'
import { afterEach, beforeEach, mock, test } from 'node:test'
import { AudioOutput } from '#audio/AudioOutput'
import { Audition } from '#audio/Audition'
import { decibels } from '#audio/Channel'
import { Player } from '#audio/Player'
import { SoundCache } from '#audio/SoundCache'
import { Mix } from '#domain/Mix'
import type { PlayableTrack } from '#domain/Track'
import { Api } from '#services/Api'
import { FakeAudio, type FakeParam } from '#unit/FakeAudio'
import { Fixtures } from '#unit/Fixtures'

const track = (bpm: number, i: number): PlayableTrack =>
  Fixtures.track(bpm, { file: `t${i}`, title: `T${i}`, len: FakeAudio.LENGTH })
const mixOf = (...tempos: number[]): Mix => {
  const mix = new Mix()
  for (const [i, bpm] of tempos.entries()) mix.add(track(bpm, i))
  return mix
}
const settle = async (): Promise<void> => {
  for (let i = 0; i < 30; i++) await Promise.resolve()
}
let audio: FakeAudio
let output: AudioOutput
let sounds: SoundCache
let player: Player
let errors: string[]
const onError = (e: Error): void => {
  errors.push(e.message)
}
const files = (): string[] => audio.requests.map((r) => r.file)

beforeEach(() => {
  mock.timers.enable({ apis: ['setInterval'] })
  audio = new FakeAudio()
  audio.install()
  errors = []
  output = new AudioOutput()
  sounds = new SoundCache(new Api(), output)
  player = new Player(output, sounds, { onState: () => undefined, onError })
})
afterEach(() => {
  player.stop()
  mock.timers.reset()
})
const advance = async (seconds: number): Promise<void> => {
  audio.now += seconds
  mock.timers.tick(500)
  await settle()
}
const startedAt = (): number => player.run?.startedAt ?? Number.NaN

test('starts in the middle of a track at the right place and speed', async () => {
  await player.play(mixOf(150, 146), 20)
  const [at, offset] = audio.sources[0].started
  Fixtures.close(at, startedAt())
  Fixtures.close(offset, 20.5)
  audio.now = startedAt() + 3
  Fixtures.close(player.position, 23)
})
test('the next track is loaded ahead and starts exactly on its place, at the master tempo in its own key', async () => {
  const mix = mixOf(150, 146, 154)
  const [, second] = mix.clips
  await player.play(mix, 0)
  assert.equal(audio.sources.length, 1)
  await advance(second.start - 30)
  assert.equal(audio.sources.length, 2)
  assert.deepEqual(files(), ['t0', 't1'], 'the third track is not loaded yet')
  Fixtures.close(audio.requests[1].rate, 150 / 146)
  const { started, playbackRate } = audio.sources[1]
  assert.equal(playbackRate.value, 1, 'speeding up here would change the key')
  Fixtures.close(started[0], startedAt() + second.start)
  Fixtures.close(started[1], (second.in * 146) / 150)
  Fixtures.close(started[2], second.end - second.start)
})
test('finished tracks leave the memory', async () => {
  const mix = mixOf(150, 150, 150, 150)
  await player.play(mix, 0)
  await advance(mix.clips[2].start + 40)
  await advance(1)
  assert.ok(sounds.size <= 2, `${sounds.size} held`)
})
test('stops by itself at the end of the mix', async () => {
  const mix = mixOf(150)
  await player.play(mix, mix.total - 2)
  await advance(3)
  assert.ok(!player.playing && audio.sources[0].stopped)
})
test('stopping while loading never starts the sound', async () => {
  const playing = player.play(mixOf(150), 0)
  player.stop()
  await playing
  await settle()
  assert.equal(audio.sources.length, 0)
  assert.ok(!player.active)
})
test('two quick starts leave one sounding', async () => {
  const mix = mixOf(150)
  await Promise.all([player.play(mix, 0), player.play(mix, 30)])
  assert.equal(audio.sources.filter((s) => !s.stopped).length, 1)
  assert.equal(player.run?.from, 30)
})
test('a file that cannot be read is reported and can be tried again', async () => {
  audio.broken = true
  await player.play(mixOf(150), 0)
  assert.deepEqual(errors, ['gone'])
  assert.ok(!player.active)
  audio.broken = false
  await player.play(mixOf(150), 0)
  assert.ok(player.playing)
})
test('EQ curves are replaced, not piled up, when the transition changes while playing', async () => {
  const mix = mixOf(150, 150)
  const from = mix.clips[1].start + 5
  await player.play(mix, from)
  audio.now += 2
  mix.clips[1].inLevel = 0.3
  player.redraw()
  assert.equal(player.run?.channels.size, 2)
  for (const [j, channel] of player.run?.channels ?? []) {
    const controls = channel.controls as unknown as FakeParam[]
    for (const control of controls) assert.equal(control.curves.length, 1)
    const { values, at } = controls[3].curves[0]
    Fixtures.close(values[0], mix.gains(j, from + at - startedAt())[3])
  }
})
test('tracks made ready beforehand are not loaded again, and another tempo is loaded anew', async () => {
  const mix = mixOf(150, 146)
  const place = mix.clips[1].start + 1
  player.warm(
    mix,
    mix.clips.map((c) => c.track)
  )
  await settle()
  assert.equal(audio.sources.length, 0)
  await player.play(mix, place)
  assert.equal(audio.requests.length, 2)
  assert.equal(audio.sources.length, 2)
  mix.tempo = 148
  mix.layout()
  await player.play(mix, mix.clips[1].start + 1)
  assert.deepEqual(
    audio.requests.slice(2).map((r) => r.rate),
    [148 / 150, 148 / 146]
  )
})
test('silence is really quiet and full is untouched', () => {
  assert.equal(decibels(1), 0)
  assert.equal(decibels(0), -40)
  assert.ok(decibels(0.5) < -15)
})
test('quick listening starts a third in, jumps without loading again, and stops', async () => {
  const states: (string | undefined)[] = []
  const audition = new Audition(new Api(), output, { onState: () => states.push(audition.track?.title), onError })
  const heard = track(140, 9)
  await audition.play(heard)
  assert.ok(audition.playing)
  Fixtures.close(audio.sources[0].started[1], 66)
  await audition.play(heard, 0.5)
  assert.equal(audio.requests.length, 1)
  assert.equal(audio.sources[1].started[1], 100)
  assert.ok(audio.sources[0].stopped)
  audition.stop()
  assert.equal(audition.track, null)
  assert.equal(states.at(-1), undefined)
})
