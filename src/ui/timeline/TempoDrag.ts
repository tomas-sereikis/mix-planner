import type { Mix, PlacedTempo } from '#domain/Mix'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'
import type { TempoLane } from '#ui/timeline/TempoLane'

const STEP = 0.5

/** A point of the master tempo */
export class TempoDrag implements ClipDrag {
  readonly cursor = 'grabbing'
  readonly #mix: Mix
  readonly #lane: TempoLane
  readonly #placed: PlacedTempo
  readonly #bpm: number

  constructor(mix: Mix, lane: TempoLane, placed: PlacedTempo) {
    this.#mix = mix
    this.#lane = lane
    this.#placed = placed
    this.#bpm = placed.point.bpm
  }
  move({ seconds, down }: DragStep): void {
    // Straight up or down keeps a tempo that is not a round one until it is really changed
    const change = Math.round(this.#lane.change(down) / STEP) * STEP,
      bpm = change ? Math.round((this.#bpm + change) / STEP) * STEP : this.#bpm
    this.#mix.setTempo(this.#placed, { second: this.#placed.second + seconds, bpm: this.#lane.limit(bpm) })
  }
}
