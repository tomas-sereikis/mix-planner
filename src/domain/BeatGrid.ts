import { EPS } from '#domain/math'
import type { PlayableTrack } from '#domain/Track'

export const PHRASE = 32

/** Beats, bars and 32-beat phrases of one track, in the track's own seconds */
export class BeatGrid {
  readonly #track: PlayableTrack

  constructor(track: PlayableTrack) {
    this.#track = track
  }

  get beat(): number {
    return 60 / this.#track.bpm
  }
  get bar(): number {
    return 4 * this.beat
  }

  /** The 32 lines. Until the track is analysed they are counted from Traktor's grid */
  get phrases(): readonly number[] {
    const { phrases, grid, len } = this.#track
    if (phrases && phrases.length > 1) return phrases
    const first = grid ?? 0,
      count = Math.max(1, Math.floor((len - first) / (PHRASE * this.beat)))
    return Array.from({ length: count + 1 }, (_, i) => first + i * PHRASE * this.beat)
  }

  /** A line every `step` beats, counted from the 32 lines */
  lines(step = 4): number[] {
    const phrases = this.phrases,
      gap = step * this.beat,
      lines: number[] = []
    for (let x = phrases[0] - gap; x >= -EPS; x -= gap) lines.unshift(Math.max(0, x))
    phrases.forEach((line, i) => {
      const end = phrases[i + 1] ?? this.#track.len + EPS
      lines.push(line) // also when it falls on the very end of the file
      for (let x = line + gap; x < end - 0.05; x += gap) lines.push(x)
    })
    return lines
  }

  /** From the first 32 line to the last: what of the track is used unless it is cut by hand */
  get whole(): { in: number; out: number } {
    const phrases = this.phrases
    return { in: Math.max(0, phrases[0]), out: Math.min(this.#track.len, phrases[phrases.length - 1]) }
  }

  /** Where a second sits: the number of its phrase (0 before the first) and the beat 0..31 in it */
  position(second: number): { phrase: number; beat: number } {
    const phrases = this.phrases
    let i = -1
    while (i + 1 < phrases.length && phrases[i + 1] <= second + EPS) i++
    const beat = Math.floor((second - phrases[Math.max(0, i)]) / this.beat + 0.05)
    return { phrase: i + 1, beat: ((beat % PHRASE) + PHRASE) % PHRASE }
  }

  /** Moves the 32 lines by some beats; the track is then taken as correct */
  shift(beats: number): void {
    const track = this.#track,
      long = PHRASE * this.beat,
      phrases = this.phrases.map((x) => x + beats * this.beat)
    while (phrases[0] - long >= -EPS) phrases.unshift(phrases[0] - long)
    while (phrases[phrases.length - 1] + long <= track.len + EPS) phrases.push(phrases[phrases.length - 1] + long)
    track.phrases = phrases.filter((x) => x >= -EPS && x <= track.len + EPS).map((x) => Math.max(0, x))
    track.grid = track.phrases[0] % this.bar
    track.confidence = 1
  }
}
