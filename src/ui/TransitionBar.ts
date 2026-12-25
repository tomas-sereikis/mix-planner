import type { App } from '#app/App'
import { byId, targetOf } from '#ui/dom'
import { BAND_STYLES, type ShownBand } from '#ui/timeline/bandStyles'

const SHOWN: readonly ShownBand[] = ['volume', 'low', 'mid', 'high', 'tempo']
/** Lengths offered, in bars */
const LENGTHS = [4, 8, 16, 32, 64]

/** Length of the selected transition, and which band the timeline shows */
export class TransitionBar {
  readonly #app: App
  readonly #element = byId('trx')

  constructor(app: App) {
    this.#app = app
    this.#element.onclick = (e) => this.#press(targetOf(e, 'button'))
  }

  render(): void {
    const { mix, selected, band } = this.#app,
      clip = mix.clips.at(selected)
    if (!mix.clips.length) {
      this.#element.innerHTML = ''
      return
    }
    const bands = SHOWN.map((name) => {
      const { label, color } = BAND_STYLES[name]
      return `<button class="${name === band ? 'on' : ''}" data-band="${name}" style="--lv:${color}" title="${name === 'tempo' ? 'Change the tempo along the mix' : `Show and change the ${label} of the transitions`}">${label}</button>`
    })
    const choice = `<span class="seg">${bands.join('')}</span>`
    if (!clip) {
      this.#element.innerHTML = choice
      return
    }
    const lengths = LENGTHS.map(
      (bars) =>
        `<button class="${clip.overlap === bars ? 'on' : ''}" data-b="${bars}" title="Transition length: ${bars * 4} beats">${bars * 4}</button>`
    )
    this.#element.innerHTML = `<span class="lbl">${selected}→${selected + 1}</span><span class="seg">${lengths.join('')}</span>${choice}<button id="hear" title="Play this transition">▶<span> PREVIEW</span></button>`
  }

  #press(button: HTMLElement | null): void {
    if (!button) return
    const { b: bars, band } = button.dataset
    if (button.id === 'hear') this.#app.previewTransition()
    else if (bars) this.#app.setOverlap(Number(bars))
    else if (band) this.#app.showBand(band as ShownBand)
  }
}
