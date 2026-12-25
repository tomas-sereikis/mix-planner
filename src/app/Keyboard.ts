import type { App } from '#app/App'
import { Dropdown } from '#ui/Dropdown'
import { blurFocused, byId } from '#ui/dom'

type Command = () => void
const ZOOM = 1.8

/** Keys that work anywhere in the window */
export class Keyboard {
  readonly #app: App
  readonly #search = byId<HTMLInputElement>('q')
  /** Also while typing in the search box */
  readonly #always: Record<string, Command>
  /** By lower-case key */
  readonly #commands: Record<string, Command>

  constructor(app: App) {
    this.#app = app
    this.#always = {
      arrowdown: () => app.browser.step(1),
      arrowup: () => app.browser.step(-1),
      enter: () => app.browser.addCurrent(),
    }
    this.#commands = {
      ' ': () => app.playback.toggle(),
      '+': () => app.timeline.zoom(ZOOM),
      '=': () => app.timeline.zoom(ZOOM),
      '-': () => app.timeline.zoom(1 / ZOOM),
      i: () => app.cut('start'),
      o: () => app.cut('end'),
      f: () => (app.follow = !app.follow),
      s: () => app.browser.findAlike(),
      n: () => app.browser.toggleMaybe(),
      p: () => app.browser.listenToCurrent(),
      arrowright: () => app.browser.stepKey(1),
      arrowleft: () => app.browser.stepKey(-1),
      m: () => app.browser.toggleKeyMode(),
    }
    addEventListener('keydown', (e) => this.#press(e))
    // A focused button would otherwise also react to Space and Enter
    addEventListener('mouseup', () => {
      if (document.activeElement instanceof HTMLButtonElement) blurFocused()
    })
  }

  #press(event: KeyboardEvent): void {
    const key = event.key.toLowerCase(),
      typing = event.target instanceof HTMLInputElement
    if (key === 'escape') {
      this.#escape(event.target)
      return
    }
    const command =
      event.metaKey || event.ctrlKey ? this.#withCommandKey(key, event.shiftKey, typing) : this.#plain(key, event)
    if (!command) return
    event.preventDefault()
    if (!(event.repeat && (key === ' ' || key === 'enter'))) command()
  }
  #withCommandKey(key: string, shift: boolean, typing: boolean): Command | undefined {
    if (key === 'f') return () => this.#search.select()
    if (key === 's') return () => this.#app.title.save()
    if (key === 'z' && !typing) return () => (shift ? this.#app.redo() : this.#app.undo())
    return undefined
  }
  #plain(key: string, { altKey, target }: KeyboardEvent): Command | undefined {
    const typing = target instanceof HTMLInputElement
    if (altKey || (typing && target !== this.#search)) return undefined
    return this.#always[key] ?? (typing ? undefined : this.#commands[key])
  }
  #escape(target: EventTarget | null): void {
    this.#app.menu.close()
    this.#app.browser.closeMenu()
    Dropdown.close()
    if (!(target instanceof HTMLInputElement)) return
    if (target === this.#search) this.#app.browser.clearSearch()
    target.blur()
  }
}
