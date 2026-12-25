import type { Clip } from '#domain/Clip'
import type { Mix } from '#domain/Mix'
import type { SpeedCurve } from '#domain/SpeedCurve'

/** One track as Rust plays it. Seconds are real time from the start of the mix */
export interface Part {
  file: string
  speed: string
  at: number
  /** Seconds of the track at that speed; no end: the whole of it */
  from: number
  to: number | null
  /** Second, low, mid, high, volume, with straight lines between them; two at one second make a jump */
  fades: number[][]
}
interface Entry {
  clip: Clip
  readonly speed: SpeedCurve
  readonly part: Part & { to: number }
}

/** On either side of a jump */
const NEXT_TO = 1e-6

/** The mix as it was sent to be played, and what of it is heard at any time, also while the mix is edited on */
export class Score {
  readonly #entries: Entry[]
  #mix: Mix

  constructor(mix: Mix, clips: readonly Clip[] = mix.clips) {
    this.#mix = mix
    this.#entries = clips.map((clip) => {
      const speed = mix.speedOf(clip),
        [from, to] = [speed.timeOf(clip.in), speed.timeOf(clip.out)]
      return {
        clip,
        speed,
        part: {
          file: clip.track.file,
          speed: String(speed),
          at: mix.toClock(clip.start),
          from,
          to,
          fades: Score.#fades(mix, clip),
        },
      }
    })
  }

  get parts(): Part[] {
    return this.#entries.map(({ part }) => part)
  }
  /** Undo gives new clips: each entry goes over to the one with its track */
  attach(mix: Mix): void {
    if (this.#mix === mix) return
    this.#mix = mix
    const taken = new Set<Clip>()
    for (const entry of this.#entries) {
      const clip = mix.clips.find((c) => c.track === entry.clip.track && !taken.has(c))
      if (!clip) continue
      taken.add(clip)
      entry.clip = clip
    }
  }
  /** Mix second heard at a time, as the clips lie now: an edit moves the playhead, the sound itself goes on */
  secondAt(time: number): number {
    const mix = this.#mix,
      places = this.#entries
        .filter(({ clip, part: { at, from, to } }) => mix.clips.includes(clip) && time >= at && time < at + to - from)
        .map(({ clip, speed, part }) => ({ clip, second: mix.toMix(clip, speed.placeAt(time - part.at + part.from)) })),
      place = places.find(({ clip, second }) => clip.covers(second)) ?? places.at(0)
    if (place) return Math.min(Math.max(place.second, place.clip.start), place.clip.end)
    return Math.min(Math.max(mix.fromClock(time), 0), mix.total)
  }

  static #fades(mix: Mix, clip: Clip): number[][] {
    const index = mix.clips.indexOf(clip),
      places = [clip, mix.clips.at(index + 1)].flatMap((c) => {
        const length = c && mix.clips.indexOf(c) ? mix.overlapSeconds(c) : 0
        return c && length ? [c.start, c.start + c.swap * length, c.start + length] : []
      })
    return [...new Set(places)]
      .sort((a, b) => a - b)
      .flatMap((place) =>
        [place - NEXT_TO, place + NEXT_TO]
          .filter((second) => clip.covers(second))
          .map((second) => [mix.toClock(place), ...mix.gains(index, second)])
      )
  }
}
