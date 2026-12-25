import type { App } from '#app/App'
import type { MixSummary } from '#services/Api'
import { byId, escapeHtml, plural, targetOf } from '#ui/dom'

/** The menu of all mixes */
export class MixMenu {
  readonly #app: App
  readonly #button = byId('mixbtn')
  #menu: HTMLElement | null = null

  constructor(app: App) {
    this.#app = app
    this.#button.onclick = () => void this.#toggle()
    addEventListener('mousedown', (e) => !targetOf(e, '.pop,#mixbtn') && this.close(), true)
  }

  close(): void {
    this.#menu?.remove()
    this.#menu = null
  }

  async #toggle(): Promise<void> {
    if (this.#menu) {
      this.close()
      return
    }
    await this.#app.document.flush()
    try {
      this.#show(await this.#app.api.mixes())
    } catch (error) {
      this.#app.status.error(error as Error)
    }
  }
  #show(mixes: MixSummary[]): void {
    const { id } = this.#app.document,
      menu = document.createElement('div'),
      { left, bottom } = this.#button.getBoundingClientRect()
    menu.className = 'pop'
    menu.style.left = `${left}px`
    menu.style.top = `${bottom + 4}px`
    const item = (mix: MixSummary): string =>
      `<div class="it ${mix.id === id ? 'on' : ''}" data-id="${escapeHtml(mix.id)}">${escapeHtml(mix.name)}<span>${plural(mix.tracks, 'track')}</span></div>`
    menu.innerHTML =
      '<div class="it" data-a="new">New mix</div><div class="it" data-a="copy">Duplicate</div>' +
      (id ? '<div class="it danger" data-a="delete">Delete this mix</div>' : '') +
      (mixes.length ? '<hr>' : '') +
      mixes.map(item).join('')
    menu.onclick = (e) => void this.#choose(targetOf(e, '.it'))
    document.body.append(menu)
    this.#menu = menu
  }
  async #choose(item: HTMLElement | null): Promise<void> {
    if (!item) return
    const { a: action, id, sure } = item.dataset
    if (action === 'delete' && !sure) {
      item.dataset.sure = 'yes'
      item.textContent = `Click again to delete “${this.#app.document.name}”`
      return
    }
    this.close()
    try {
      if (id) await this.#app.openMix(id)
      else if (action === 'new') await this.#app.newMix()
      else if (action === 'copy') await this.#app.duplicateMix()
      else await this.#app.deleteMix()
    } catch (error) {
      this.#app.status.error(error as Error)
    }
  }
}
