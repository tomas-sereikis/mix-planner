import type { Part } from '#audio/Score'
import type { Api, SoundReply, Start } from '#services/Api'

/** Whoever has something played */
export interface SoundOwner {
  /** It came to its end */
  ended(): void
  failed(error: Error): void
}
/** Milliseconds between two looks at what is really heard */
const LOOK_EVERY = 500
/** Seconds by which the shown place may be off: correcting less would only make it tremble */
const TOLERANCE = 0.008

const now = (): number => performance.now() / 1000

/** The player on the Rust side: one thing is heard at a time, and whoever plays last has it */
export class SoundCard {
  readonly #api: Api
  #owner: SoundOwner | null = null
  /** Rust ignores a request that was overtaken by a newer one; the time keeps the order also when the page is loaded anew */
  #turn = Date.now()
  #total = 0
  /** Second heard at time 0 of the page */
  #zero = 0
  #looking: ReturnType<typeof setTimeout> | undefined

  constructor(api: Api) {
    this.#api = api
  }

  /** Second of the score being heard */
  get second(): number {
    return Math.min(this.#zero + now(), this.#total)
  }
  get total(): number {
    return this.#total
  }

  /** Whether it sounds now; false when something else was asked for meanwhile */
  play(owner: SoundOwner, parts: Part[], start: Start): Promise<boolean> {
    clearTimeout(this.#looking)
    this.#owner = owner
    return this.#ask((turn) => this.#api.play(turn, parts, start))
  }
  /** The score was edited: what is heard goes on */
  async change(owner: SoundOwner, parts: Part[]): Promise<boolean> {
    return this.#owner === owner && (await this.#ask((turn) => this.#api.change(turn, parts)))
  }
  stop(owner: SoundOwner): void {
    if (this.#owner !== owner) return
    this.#owner = null
    clearTimeout(this.#looking)
    this.#api.stop(++this.#turn).catch((e: unknown) => owner.failed(e as Error))
  }
  /** Makes tracks ready to be played at once */
  warm(parts: Part[]): void {
    // What is wrong with a track is told when it is really played
    this.#api.warm(this.#turn, parts).catch(() => undefined)
  }

  async #ask(request: (turn: number) => Promise<SoundReply>): Promise<boolean> {
    const turn = ++this.#turn
    try {
      const reply = await request(turn)
      if (turn !== this.#turn) return false
      this.#zero = reply.second - now()
      this.#take(reply)
      return true
    } catch (error) {
      if (turn !== this.#turn) return false
      throw error
    }
  }
  #take({ playing, second, total, error }: SoundReply): void {
    const owner = this.#owner,
      zero = second - now()
    this.#total = total
    if (Math.abs(zero - this.#zero) > TOLERANCE) this.#zero = zero
    if (error) owner?.failed(new Error(error))
    if (playing) {
      const left = Math.max(0, total - second) * 1000 + 20
      clearTimeout(this.#looking)
      this.#looking = setTimeout(() => void this.#look(), Math.min(LOOK_EVERY, left))
    } else {
      this.#owner = null
      // Whoever asked gets its answer first
      setTimeout(() => this.#owner !== owner && owner?.ended())
    }
  }
  async #look(): Promise<void> {
    const turn = this.#turn
    try {
      const reply = await this.#api.sound()
      if (turn === this.#turn) this.#take(reply)
    } catch (error) {
      if (turn === this.#turn) this.#owner?.failed(error as Error)
    }
  }
}
