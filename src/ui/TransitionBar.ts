import type { App } from '#app/App'
import { isMode, MODES } from '#domain/transitions'
import { byId, targetOf } from '#ui/dom'

/** Lengths offered, in bars */
const LENGTHS = [4, 8, 16, 32, 64]

/** Length and kind of the selected transition */
export class TransitionBar {
  readonly #app: App
  readonly #element = byId('trx')

  constructor(app: App) {
    this.#app = app
    this.#element.onclick = (e) => this.#press(targetOf(e, 'button'))
  }

  render(): void {
    const { mix, selected } = this.#app,
      clip = mix.clips.at(selected)
    if (!clip) {
      this.#element.innerHTML = ''
      return
    }
    const lengths = LENGTHS.map(
      (bars) =>
        `<button class="${clip.overlap === bars ? 'on' : ''}" data-b="${bars}" title="Transition length: ${bars * 4} beats">${bars * 4}</button>`
    )
    const modes = MODES.map(
      (m) => `<button class="${clip.mode === m ? 'on' : ''}" data-m="${m}">${m.toUpperCase()}</button>`
    )
    this.#element.innerHTML = `<span class="lbl">${selected}→${selected + 1}</span><span class="seg">${lengths.join('')}</span><span class="seg">${modes.join('')}</span><button id="hear" title="Play this transition">▶<span> PREVIEW</span></button>`
  }

  #press(button: HTMLElement | null): void {
    if (!button) return
    const { b: bars, m: mode } = button.dataset
    if (button.id === 'hear') this.#app.previewTransition()
    else if (bars) this.#app.setOverlap(Number(bars))
    else if (mode && isMode(mode)) this.#app.setMode(mode)
  }
}
