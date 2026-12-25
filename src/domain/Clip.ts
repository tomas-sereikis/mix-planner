import { BeatGrid } from '#domain/BeatGrid'
import type { PlayableTrack } from '#domain/Track'
import type { TransitionShape } from '#domain/transitions'

/** A track's part in the mix. It plays track seconds [in, out], stretched to the master tempo */
export class Clip implements TransitionShape {
  readonly track: PlayableTrack
  readonly grid: BeatGrid
  in: number
  out: number
  /** Mix seconds, worked out by Mix.layout() */
  start = 0
  end = 0
  /** Bars shared with the clip before it */
  overlap = 32
  /** Where in the overlap the bass changes over, 0..1 */
  swap = 0.5
  inFrom: number | null = null
  inLevel: number | null = null
  /** Of the clip before it: the whole transition is kept with the incoming track */
  outLevel: number | null = null
  outTo: number | null = null
  /** Cut by hand: a new analysis no longer moves its ends */
  trimmed = false

  constructor(track: PlayableTrack) {
    this.track = track
    this.grid = new BeatGrid(track)
    ;({ in: this.in, out: this.out } = this.grid.whole)
  }

  /** Whole bars of the track in use */
  get bars(): number {
    return Math.floor((this.out - this.in) / this.grid.bar + 1e-6)
  }
  covers(second: number): boolean {
    return second >= this.start && second <= this.end
  }
  useWhole(): void {
    ;({ in: this.in, out: this.out } = this.grid.whole)
  }
}
