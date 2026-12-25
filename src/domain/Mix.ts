import { Clip, type TempoPoint } from '#domain/Clip'
import { clamp, EPS, nearest } from '#domain/math'
import type { SavedClip, SavedLevels, SavedMix } from '#domain/SavedMix'
import { SpeedCurve, type SpeedPoint } from '#domain/SpeedCurve'
import { isPlayable, type PlayableTrack, type Track } from '#domain/Track'
import { type Gains, incoming, type LevelName, type Levels, outgoing, SILENT } from '#domain/transitions'

export type Edge = 'start' | 'end'
interface Trim {
  edge: Edge
  /** Track second */
  to: number
  /** Snap to the nearest 32 instead of 4 beats */
  coarse?: boolean
}
/** The shortest a track may be cut to, in bars */
const SHORTEST = 8
const DEFAULT_BPM = 128

/** A transition as it was before an edit */
interface TransitionState {
  overlap: number
  swap: number
  on32: boolean
}

/** A change of tempo as it lies in the mix */
export interface PlacedTempo {
  readonly clip: Clip
  readonly point: TempoPoint
  readonly second: number
}
export const SLOWEST = 60
export const FASTEST = 220

/**
 * The mix itself, without any screen or sound: positions, snapping to the 32s, tempo and EQ.
 * Its seconds are those at the starting tempo, so a beat is equally long everywhere, also where the tempo changes;
 * toClock() and fromClock() give real time.
 */
export class Mix {
  readonly clips: Clip[] = []
  /** Changes of tempo that are in use, in order */
  tempoPoints: readonly PlacedTempo[] = []
  #speeds = new SpeedCurve([{ x: 0, speed: 1 }])
  /** Master BPM at the start; null: the first track's */
  tempo: number | null = null

  get bpm(): number {
    return this.tempo ?? this.clips.at(0)?.track.bpm ?? DEFAULT_BPM
  }
  /** Seconds of a bar at the master tempo */
  get bar(): number {
    return 240 / this.bpm
  }
  get total(): number {
    return this.clips.at(-1)?.end ?? 0
  }
  /** Master BPM at a mix second */
  bpmAt(second: number): number {
    return this.bpm * this.#speeds.speedAt(second)
  }
  /** Real time from the start of the mix */
  toClock(second: number): number {
    return this.#speeds.timeOf(second)
  }
  fromClock(time: number): number {
    return this.#speeds.placeAt(time)
  }
  /** The clip heard at a mix second; in a transition the incoming one, after the end the last one */
  clipAt(second: number): Clip | undefined {
    return this.clips.findLast((c) => c.start <= second + EPS) ?? this.clips.at(0)
  }
  /** Track seconds per mix second: a slower track runs faster to reach the master tempo */
  rate(track: PlayableTrack): number {
    return this.bpm / track.bpm
  }
  overlapSeconds(clip: Clip): number {
    return clip.overlap * this.bar
  }
  toTrack(clip: Clip, second: number): number {
    return clip.in + (second - clip.start) * this.rate(clip.track)
  }
  toMix(clip: Clip, trackSecond: number): number {
    return clip.start + (trackSecond - clip.in) / this.rate(clip.track)
  }

  /* ---------- order and positions ---------- */

  /** Never more than two tracks at once: a track starts after the one before the last has ended */
  layout(): this {
    this.clips.forEach((clip, j) => {
      const length = (clip.out - clip.in) / this.rate(clip.track)
      if (j) {
        const before = this.clips[j - 1],
          room = Math.min(length, before.end - this.#earliest(j))
        clip.overlap = clamp(clip.overlap, 0, Math.max(0, Math.floor(room / this.bar + 1e-6)))
        clip.start = before.end - this.overlapSeconds(clip)
      } else clip.start = 0
      clip.end = clip.start + length
    })
    this.#placeTempo()
    return this
  }
  #earliest(j: number): number {
    return Math.max(this.clips[j - 1].start, j > 1 ? this.clips[j - 2].end : 0)
  }
  add(track: PlayableTrack, at = this.clips.length): Clip {
    const clip = new Clip(track)
    this.clips.splice(at, 0, clip)
    this.layout()
    return clip
  }
  remove(j: number): void {
    this.clips.splice(j, 1)
    this.layout()
  }
  /** Returns the clip's new index */
  move(j: number, by: number): number {
    const to = j + by
    if (to < 0 || to >= this.clips.length) return j
    this.clips.splice(to, 0, ...this.clips.splice(j, 1))
    this.layout()
    return to
  }
  /** A track's analysis arrived or its grid was moved: clips that were not cut by hand follow it */
  regrid(track: Track): void {
    for (const clip of this.clips) if (clip.track === track && !clip.trimmed) clip.useWhole()
    this.layout()
  }

  /* ---------- tempo ---------- */

  #placeTempo(): void {
    this.tempoPoints = this.clips
      .flatMap((clip) => clip.tempo.map((point) => ({ clip, point, second: this.toMix(clip, point.at) })))
      .filter(({ clip, second }) => second >= clip.start - EPS && second <= clip.end + EPS)
      .sort((a, b) => a.second - b.second)
    const changes = this.tempoPoints.map(({ second, point }) => ({ x: second, speed: point.bpm / this.bpm }))
    this.#speeds = new SpeedCurve([{ x: 0, speed: 1 }, ...changes])
  }
  /** Adds a place where the tempo can be set, without changing it yet. It belongs to the track heard there */
  addTempo(second: number): PlacedTempo | undefined {
    const clip = this.clips.find((c) => c.covers(second))
    if (!clip) return undefined
    const at =
        second < EPS ? clip.in : clamp(nearest(clip.grid.lines(4), this.toTrack(clip, second)), clip.in, clip.out),
      point = { at, bpm: Math.round(this.bpmAt(this.toMix(clip, at)) * 10) / 10 }
    clip.tempo.push(point)
    this.layout()
    return this.tempoPoints.find((p) => p.point === point)
  }
  /** Moves it to the nearest 4 beats within its track; one at the start of the mix stays there */
  setTempo({ clip, point }: PlacedTempo, { second, bpm }: { second: number; bpm: number }): void {
    const atStart = this.toMix(clip, point.at) < EPS
    if (!atStart) point.at = clamp(nearest(clip.grid.lines(4), this.toTrack(clip, second)), clip.in, clip.out)
    point.bpm = clamp(bpm, SLOWEST, FASTEST)
    this.layout()
  }
  removeTempo({ clip, point }: PlacedTempo): void {
    clip.tempo = clip.tempo.filter((p) => p !== point)
    this.layout()
  }
  /** How fast a clip's track is played at each of its own seconds */
  speedOf(clip: Clip): SpeedCurve {
    const { start, end } = clip,
      rate = this.rate(clip.track),
      point = (second: number, speed: number): SpeedPoint => ({ x: this.toTrack(clip, second), speed: speed * rate })
    return new SpeedCurve([
      point(start, this.#speeds.speedAt(start)),
      ...this.#speeds.points.filter((p) => p.x > start && p.x < end).map((p) => point(p.x, p.speed)),
      point(end, this.#speeds.speedAt(end)),
    ])
  }

  /* ---------- transitions ---------- */

  /** Puts the bass swap `x` seconds into the overlap, on the incoming track's nearest 4 beats, or 32 with `coarse` */
  setSwap(j: number, x: number, coarse = false): void {
    const clip = this.clips[j],
      length = this.overlapSeconds(clip)
    const inside = (step: number): number[] =>
      clip.grid
        .lines(step)
        .map((line) => (line - clip.in) / this.rate(clip.track))
        .filter((v) => v >= -0.01 && v <= length + 0.01)
    let places = length ? inside(coarse ? 32 : 4) : []
    if (length && !places.length) places = inside(4)
    clip.swap = places.length ? clamp(nearest(places, x) / length, 0, 1) : 0.5
  }
  setOverlap(j: number, bars: number): void {
    const clip = this.clips[j]
    clip.overlap = bars
    this.layout()
    this.setSwap(j, this.overlapSeconds(clip) / 2)
  }
  /**
   * Moves clip j to start at mix second `want`, on a bar of the clip before it; `coarse`: their 32s together.
   * If it would then end first, the end of the clip before it is cut.
   */
  slide(j: number, want: number, coarse = false): void {
    const clip = this.clips[j],
      before = this.clips[j - 1],
      swap = clip.swap * this.overlapSeconds(clip),
      step = coarse ? 32 : 4,
      own = clip.grid.lines(step).find((line) => line >= clip.in - EPS) ?? clip.in,
      lead = (own - clip.in) / this.rate(clip.track),
      earliest = this.#earliest(j)
    const places = before.grid
      .lines(step)
      .map((line) => this.toMix(before, line) - lead)
      .filter((v) => v >= earliest - 0.01 && v <= before.end + 0.01)
    const start = places.length ? nearest(places, want) : Math.max(earliest, want)
    this.#makeRoom(clip, before, start)
    clip.overlap = Math.max(0, Math.round((before.end - start) / this.bar))
    this.layout()
    this.setSwap(j, Math.min(swap, this.overlapSeconds(clip)))
  }
  #makeRoom(clip: Clip, before: Clip, start: number): void {
    const longest = Math.floor((clip.out - clip.in) / this.rate(clip.track) / this.bar + 1e-6) * this.bar,
      excess = before.end - (start + longest)
    if (excess <= EPS) return
    before.out -= excess * this.rate(before.track)
    before.end -= excess
    before.trimmed = true
  }
  /** Beats by which clip j's 32 lines miss those of the clip before it, measured where the bass changes over. 0 = on the 32 */
  offBy(j: number): number {
    const clip = this.clips[j],
      before = this.clips[j - 1],
      swapAt = clip.start + clip.swap * this.overlapSeconds(clip),
      line = nearest(clip.grid.phrases, this.toTrack(clip, swapAt))
    return before.grid.position(this.toTrack(before, this.toMix(clip, line))).beat
  }

  /* ---------- cutting ---------- */

  /** Remembers how everything is laid out; calling the result puts it back. For drags, which start anew at every move */
  remember(): () => void {
    const saved = this.clips.map((clip) => {
      const { in: from, out, overlap, swap, trimmed } = clip
      return { clip, was: { in: from, out, overlap, swap, trimmed } }
    })
    return () => {
      for (const { clip, was } of saved) Object.assign(clip, was)
      this.layout()
    }
  }

  /**
   * Moves one end of clip j. Its sound and the other tracks stay where they are in the mix, only the overlap changes;
   * a neighbour comes closer only when there would be silence between them.
   */
  trim(j: number, { edge, to, coarse = false }: Trim): void {
    const clip = this.clips[j],
      changed = edge === 'start' ? clip : this.clips.at(j + 1),
      swapAt = changed ? changed.start + changed.swap * this.overlapSeconds(changed) : 0,
      line = nearest(clip.grid.lines(coarse ? 32 : 4), to),
      start = this.#setEnd(clip, edge, line)
    clip.trimmed = true
    if (edge === 'end') clip.end = start + (clip.out - clip.in) / this.rate(clip.track)
    const before = edge === 'start' ? this.clips.at(j - 1) : clip,
      index = edge === 'start' ? j : j + 1
    if (!changed || !index || !before) {
      this.layout()
      return
    }
    const wanted = edge === 'start' ? start : changed.start
    changed.overlap = Math.max(0, Math.round((before.end - wanted) / this.bar))
    this.layout()
    this.setSwap(index, swapAt - changed.start)
  }
  /** Returns the mix second at which the clip then starts, if its sound is to stay in place */
  #setEnd(clip: Clip, edge: Edge, line: number): number {
    const shortest = SHORTEST * clip.grid.bar
    if (edge === 'start') {
      const was = clip.in
      clip.in = clamp(line, 0, Math.max(0, clip.out - shortest))
      return clip.start + (clip.in - was) / this.rate(clip.track)
    }
    clip.out = Math.max(clip.in + shortest, line)
    while (clip.out > clip.track.len + EPS) clip.out -= clip.grid.bar
    return clip.start
  }
  /**
   * Cuts the track that plays at `second` so that it starts or ends there. In a transition the start is the incoming
   * track's and the end the outgoing one's. Returns the clip's index, or -1 when too little of it would be left.
   */
  cut(edge: Edge, second: number): number {
    const playing = this.clips.filter((c) => c.start <= second + EPS && c.end > second + EPS),
      clip = edge === 'start' ? playing.at(-1) : playing.at(0)
    if (!clip) return -1
    const at = nearest(clip.grid.lines(4), this.toTrack(clip, second)),
      left = edge === 'start' ? clip.out - at : at - clip.in
    if (left < SHORTEST * clip.grid.bar - EPS) return -1
    const j = this.clips.indexOf(clip),
      transitions = this.transitionsOf(j),
      // With its neighbour playing too, everything can stay in place. Otherwise the neighbour comes along
      // with its whole transition, instead of being left with none
      alone = playing.length === 1 && (edge === 'start' ? j > 0 : j < this.clips.length - 1)
    this.trim(j, { edge, to: at })
    if (alone) this.settle(j, transitions)
    return j
  }
  /** The transitions into and out of clip j, to be put right by settle() after its ends were cut */
  transitionsOf(j: number): [TransitionState, TransitionState] {
    const state = (k: number): TransitionState => {
      const clip = k ? this.clips.at(k) : undefined
      return { overlap: clip?.overlap ?? 0, swap: clip?.swap ?? 0.5, on32: !!clip?.overlap && this.offBy(k) === 0 }
    }
    return [state(j), state(j + 1)]
  }
  /**
   * Both transitions keep their length if the track is still long enough for them, otherwise they share it.
   * A cut may fall between two 32 lines: the overlap then changes a little, so the tracks stay on the 32.
   */
  settle(j: number, [into, outOf]: [TransitionState, TransitionState]): void {
    const clip = this.clips[j],
      bars = clip.bars,
      first = Math.min(into.overlap, Math.max(Math.floor(bars / 2), bars - outOf.overlap))
    if (into.overlap) clip.overlap = first
    if (outOf.overlap) this.clips[j + 1].overlap = Math.min(outOf.overlap, bars - first)
    this.layout()
    if (into.overlap) this.#align(j, into)
    if (outOf.overlap) this.#align(j + 1, outOf)
  }
  /** Finds the nearest length that puts the 32s together where the bass changes over */
  #align(j: number, { swap, on32 }: TransitionState): void {
    const clip = this.clips[j],
      wanted = clip.overlap
    const fits = (bars: number): boolean => {
      clip.overlap = bars
      this.layout()
      this.setSwap(j, swap * this.overlapSeconds(clip))
      return clip.overlap === bars && this.offBy(j) === 0
    }
    if (fits(wanted) || !on32) return
    for (let d = 1; d <= 16; d++)
      for (const bars of [wanted + d, wanted - d]) if (bars >= Math.min(wanted, 4) && fits(bars)) return
    fits(wanted)
  }

  /* ---------- sound ---------- */

  /** EQ and volume of clip j at a mix second */
  gains(j: number, second: number): Gains {
    const clip = this.clips[j],
      next = this.clips.at(j + 1)
    if (!clip.covers(second)) return SILENT
    let gains: Gains = [1, 1, 1, 1]
    if (j && clip.overlap && second < clip.start + this.overlapSeconds(clip))
      gains = incoming((second - clip.start) / this.overlapSeconds(clip), clip)
    if (next?.overlap && second > next.start) {
      const out = outgoing(Math.min(1, (second - next.start) / this.overlapSeconds(next)), next)
      gains = [gains[0] * out[0], gains[1] * out[1], gains[2] * out[2], gains[3] * out[3]]
    }
    return gains
  }

  /* ---------- files ---------- */

  toJSON(): SavedMix {
    return {
      tempo: this.tempo,
      clips: this.clips.map((c) => ({
        file: c.track.file,
        title: c.track.title,
        artist: c.track.artist,
        inP: c.in,
        outP: c.out,
        ov: c.overlap,
        swap: c.swap,
        ...c.levels.volume,
        eq: { low: c.levels.low, mid: c.levels.mid, high: c.levels.high },
        trimmed: c.trimmed,
        tempo: c.tempo.map((p) => ({ ...p })),
      })),
    }
  }
  /** What an older version did not save stays as usual */
  static #restore(levels: Levels, saved: SavedLevels = {}): void {
    for (const name of Object.keys(levels) as LevelName[]) levels[name] = saved[name] ?? levels[name]
  }
  /** Clips whose file is gone are left out and returned */
  static load(saved: SavedMix, find: (file: string) => Track | undefined): { mix: Mix; missing: SavedClip[] } {
    const mix = new Mix(),
      missing: SavedClip[] = []
    mix.tempo = saved.tempo ?? null
    for (const s of saved.clips) {
      const track = find(s.file)
      if (!isPlayable(track)) {
        missing.push(s)
        continue
      }
      const clip = new Clip(track)
      Object.assign(clip, { overlap: s.ov, swap: s.swap, trimmed: !!s.trimmed })
      clip.tempo = (s.tempo ?? []).map((p) => ({ ...p }))
      const { inFrom, inLevel, outLevel, outTo, eq } = s
      Mix.#restore(clip.levels.volume, { inFrom, inLevel, outLevel, outTo })
      for (const band of ['low', 'mid', 'high'] as const) Mix.#restore(clip.levels[band], eq?.[band])
      if (clip.trimmed) Object.assign(clip, { in: s.inP, out: s.outP })
      mix.clips.push(clip)
    }
    mix.layout()
    return { mix, missing }
  }
}
