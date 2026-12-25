/** Room for the 32 numbers above full volume, and for the handle below silence */
const TOP = 20,
  BOTTOM = 7

/** Volume as height in a clip's waveform: full at the top, silence at the bottom. In page pixels */
export class VolumeScale {
  readonly #room: number

  constructor(waveformHeight: number) {
    this.#room = Math.max(1, waveformHeight - TOP - BOTTOM)
  }
  yOf(volume: number): number {
    return TOP + (1 - volume) * this.#room
  }
  /** Change of volume for a move down by some pixels */
  change(down: number): number {
    return -down / this.#room
  }
}
