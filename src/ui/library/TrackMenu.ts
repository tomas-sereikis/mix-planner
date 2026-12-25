import type { App } from '#app/App'
import type { Track } from '#domain/Track'
import { escapeHtml, targetOf } from '#ui/dom'

interface Item {
  label: string
  /** The key that does the same */
  key?: string
  danger?: boolean
  act: () => void
}

/** What can be done with a track of the list, on the right mouse button */
export class TrackMenu {
  readonly #app: App
  #menu: HTMLElement | null = null

  constructor(app: App) {
    this.#app = app
    addEventListener('mousedown', (e) => !targetOf(e, '.pop') && this.close(), true)
    addEventListener('wheel', () => this.close(), { passive: true })
    addEventListener('resize', () => this.close())
  }

  close(): void {
    this.#menu?.remove()
    this.#menu = null
  }
  open(track: Track, { clientX, clientY }: MouseEvent): void {
    this.close()
    const items = this.#items(track),
      menu = document.createElement('div')
    menu.className = 'pop'
    menu.innerHTML = items
      .map(
        ({ label, key, danger }, i) =>
          `<div class="it ${danger ? 'danger' : ''}" data-i="${i}">${escapeHtml(label)}${key ? `<span>${key}</span>` : ''}</div>`
      )
      .join('')
    menu.onclick = (e) => {
      const item = targetOf(e, '.it')
      if (!item) return
      this.close()
      items[Number(item.dataset.i)].act()
    }
    document.body.append(menu)
    menu.style.left = `${Math.min(clientX, innerWidth - menu.offsetWidth - 8)}px`
    menu.style.top = `${Math.min(clientY, innerHeight - menu.offsetHeight - 8)}px`
    this.#menu = menu
  }

  #items(track: Track): Item[] {
    const app = this.#app,
      heard = app.audition.track === track
    return [
      { label: heard ? 'Stop listening' : 'Listen', key: 'P', act: () => app.browser.listenToCurrent() },
      { label: 'Add to the mix', key: 'Enter', act: () => app.browser.addCurrent() },
      {
        label: app.document.isMaybe(track) ? 'No longer maybe' : 'Maybe for this mix',
        key: 'N',
        act: () => app.toggleMaybe(track),
      },
      { label: 'Find what sounds alike', key: 'S', act: () => app.findAlike(track) },
      ...(track.key ? [{ label: `Show what goes after ${track.key}`, act: () => app.browser.showKey(track.key) }] : []),
      {
        label: track.hidden ? 'Show in the lists again' : 'Never show again',
        danger: !track.hidden,
        act: () => app.hide(track, !track.hidden),
      },
    ]
  }
}
