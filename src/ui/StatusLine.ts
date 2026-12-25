import { byId } from '#ui/dom'

/** The short message in the top bar */
export class StatusLine {
  readonly #element = byId('msg')
  #timer: ReturnType<typeof setTimeout> | undefined

  /** `keep`: until the next message, otherwise for a few seconds */
  say(text: string, keep = false): void {
    this.#element.textContent = text
    this.#element.title = text
    clearTimeout(this.#timer)
    if (text && !keep) this.#timer = setTimeout(() => (this.#element.textContent = ''), 6000)
  }
  error(error: Error, keep = false): void {
    this.say(error.message, keep)
  }
}
