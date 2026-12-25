import type { Part } from '#audio/Score'
import type { SoundReply, Start } from '#services/Api'

interface Asked {
  what: string
  turn: number
  parts: Part[]
  start?: Start
}

/** The Rust player without any sound: the test moves the clock and sees what was asked for */
export class FakeRust {
  static readonly LENGTH = 200
  readonly asked: Asked[] = []
  broken = false
  /** Seconds since the page was opened */
  now = 100
  /** Told with the next answer */
  error: string | null = null
  /** Holds back answers until it is called */
  release: (() => void) | null = null
  #began: { second: number; at: number } | null = null
  #total = 0

  install(): void {
    Object.assign(globalThis, { fetch: (url: string, { body }: { body: string }) => this.#answer(url, body) })
    performance.now = () => this.now * 1000
  }
  get second(): number {
    return this.#began ? Math.min(this.#total, this.#began.second + this.now - this.#began.at) : 0
  }
  /** What is heard after an edit is worked out in Rust */
  set second(second: number) {
    this.#began = { second, at: this.now }
  }
  of(what: string): Asked[] {
    return this.asked.filter((a) => a.what === what)
  }

  async #answer(url: string, body: string): Promise<object> {
    const what = new URL(url, 'http://test').pathname.split('/').at(-1) ?? '',
      request = JSON.parse(body) as Asked
    this.asked.push({ ...request, what })
    if (this.release && what !== 'stop') await new Promise<void>((done) => Object.assign(this, { release: done }))
    if (this.broken) return { ok: false, status: 400, text: () => Promise.resolve('gone') }
    if (what === 'play' || what === 'change')
      this.#total = Math.max(...request.parts.map((p) => p.at + (p.to ?? FakeRust.LENGTH) - p.from))
    if (request.start)
      this.second = 'second' in request.start ? request.start.second : request.start.share * this.#total
    if (what === 'stop') this.#began = null
    const reply: SoundReply = {
      playing: !!this.#began && this.second < this.#total,
      second: this.second,
      total: this.#total,
      held: 1,
      error: this.error,
    }
    this.error = null
    return { ok: true, json: () => Promise.resolve(reply) }
  }
}
