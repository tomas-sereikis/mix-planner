import type { App } from '#app/App'
import type { MixView } from '#services/MixView'

/** ms. The app can be quit at any moment without a word, so the view is not kept only at the end */
const EVERY = 1000

/** Remembers for every mix how it was looked at: zoom, place, playhead and the filters of the list */
export class ViewKeeper {
  readonly #app: App
  /** Whether the open mix is the one on the screen; not while another is being opened */
  #here = false
  #kept = ''

  constructor(app: App) {
    this.#app = app
    setInterval(() => this.keep(), EVERY)
    addEventListener('pagehide', () => this.keep())
  }

  keep(): void {
    const { document: file, preferences } = this.#app
    if (!this.#here || !file.id) return
    const view = JSON.stringify(this.#app.view)
    if (view === this.#kept) return
    this.#kept = view
    preferences.keepView(file.id, view)
  }
  /** Another mix is about to be opened */
  leave(): void {
    this.keep()
    this.#here = false
  }
  /** What is on the screen now belongs to the open mix */
  arrive(): void {
    this.#here = true
    this.#kept = ''
  }
  recall(id: string): MixView | null {
    try {
      return JSON.parse(this.#app.preferences.view(id) ?? 'null') as MixView | null
    } catch {
      return null
    }
  }
}
