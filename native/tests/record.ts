/** Records what the TypeScript mix does with random edits, for tests/same_as_typescript.rs. Run: node native/tests/record.ts */
import { writeFileSync } from 'node:fs'
import { Mix } from '../../src/domain/Mix.ts'
import { relate } from '../../src/domain/keys.ts'
import type { PlayableTrack } from '../../src/domain/Track.ts'
import { BANDS, type LevelName } from '../../src/domain/transitions.ts'

let seed = 7
const random = (): number => {
  seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648
  return seed / 2_147_483_648
}
const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
const between = (a: number, b: number): number => a + random() * (b - a)
const LEVELS: LevelName[] = ['inFrom', 'inLevel', 'outLevel', 'outTo']

function track(i: number): PlayableTrack {
  const bpm = pick([124, 128, 132.5, 138, 145.02, 150]),
    len = between(150, 420),
    grid = between(0, 3),
    base = { file: `/${i}`, title: `T${i}`, artist: '', bpm, key: '8m', len, grid, stars: 0, plays: 0, year: null, added: 0, folder: '', hidden: false }
  if (random() < 0.3) return base
  const phrases = [grid],
    beat = 60 / bpm
  while (phrases[phrases.length - 1] + 32 * beat < len) phrases.push(phrases[phrases.length - 1] + pick([32, 32, 32, 16, 40]) * beat)
  if (phrases[phrases.length - 1] > len) phrases.pop()
  return { ...base, phrases }
}

const cases = []
for (let n = 0; n < 60; n++) {
  const mix = new Mix(),
    tracks = Array.from({ length: 5 }, (_, i) => track(i)),
    steps = []
  for (const t of tracks) mix.add(t)
  const count = mix.clips.length
  const state = () => ({
    clips: mix.clips.map((c, j) => [
      Number(c.track.file.slice(1)), c.in, c.out, c.start, c.end, c.overlap, c.swap,
      j && c.overlap ? mix.offBy(j) : 0, c.trimmed ? 1 : 0, mix.toClock(c.start), c.grid.phrases.length,
    ]),
    gains: [0.1, 0.37, 0.6, 0.93].map((p) => mix.clips.flatMap((_, j) => [...mix.gains(j, p * mix.total)])),
    speeds: mix.clips.map((c) => { const s = mix.speedOf(c); return [s.timeOf(c.in), s.timeOf(c.out), s.placeAt(100), mix.bpmAt(c.end)] }),
    points: mix.tempoPoints.map((p) => [p.second, p.point.bpm]),
  })
  const first = structuredClone(tracks)
  for (let k = 0; k < 14; k++) {
    const kind = pick(['slide', 'swap', 'overlap', 'trim', 'cut', 'shift', 'move', 'tempo', 'addTempo', 'setTempo', 'removeTempo', 'level']),
      j = 1 + Math.floor(random() * (count - 1)),
      coarse = random() < 0.4
    let a = 0, b = 0, result = 0
    if (kind === 'slide') mix.slide(j, (a = mix.clips[j].start + between(-120, 120)), coarse)
    if (kind === 'swap') mix.setSwap(j, (a = between(0, 60)), coarse)
    if (kind === 'overlap') mix.setOverlap(j, (a = pick([4, 8, 16, 32, 64])))
    if (kind === 'trim') {
      a = random() < 0.5 ? 0 : 1
      b = a ? mix.clips[j].out - between(-60, 90) : mix.clips[j].in + between(-60, 90)
      mix.trim(j, { edge: a ? 'end' : 'start', to: b, coarse })
    }
    if (kind === 'cut') {
      a = random() < 0.5 ? 0 : 1
      result = mix.cut(a ? 'end' : 'start', (b = random() * mix.total))
    }
    if (kind === 'shift') {
      mix.clips[j].grid.shift((a = pick([-4, 4, -1, 1])))
      mix.regrid(mix.clips[j].track)
    }
    if (kind === 'move') result = mix.move(j, (a = pick([-1, 1])))
    if (kind === 'tempo') { mix.tempo = a = between(120, 150); mix.layout() }
    if (kind === 'addTempo') { a = random() * mix.total; result = mix.addTempo(a)?.second ?? -1 }
    if (kind === 'setTempo' && mix.tempoPoints.length) {
      result = Math.floor(random() * mix.tempoPoints.length)
      mix.setTempo(mix.tempoPoints[result], { second: (a = random() * mix.total), bpm: (b = between(110, 160)) })
    }
    if (kind === 'removeTempo' && mix.tempoPoints.length) { result = Math.floor(random() * mix.tempoPoints.length); mix.removeTempo(mix.tempoPoints[result]) }
    if (kind === 'level') { a = Math.floor(random() * 4); b = Math.floor(random() * 4); result = Math.round(random() * 20) / 20; mix.clips[j].levels[BANDS[a]][LEVELS[b]] = result }
    steps.push({ kind, j, coarse, a, b, result, points: mix.tempoPoints.length, after: state() })
  }
  cases.push({ tracks: first, steps })
}
const keys = ['m', 'd'].flatMap((m) => Array.from({ length: 12 }, (_, i) => `${i + 1}${m}`))
writeFileSync(new URL('./fixtures/edits.json', import.meta.url), JSON.stringify({ cases, relations: ['', ...keys].map((a) => ['', ...keys].map((b) => relate(a, b))) }))
