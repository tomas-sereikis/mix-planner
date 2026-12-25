import { escapeHtml, targetOf } from '#ui/dom'

/** A list to choose from. The hidden <select> keeps the value, the button and menu match the rest of the app */
export class Dropdown {
  static #open: { owner: Dropdown; menu: HTMLElement } | null = null
  readonly #select: HTMLSelectElement
  readonly #button = document.createElement('button')

  static {
    addEventListener('mousedown', (e) => !targetOf(e, '.pop,.dd') && Dropdown.close(), true)
    addEventListener('resize', () => Dropdown.close())
  }
  static close(): void {
    Dropdown.#open?.menu.remove()
    Dropdown.#open = null
  }

  constructor(select: HTMLSelectElement) {
    this.#select = select
    this.#button.className = 'dd'
    this.#button.dataset.for = select.id
    this.#button.onclick = () => this.#toggle()
    select.after(this.#button)
    this.refresh()
  }

  get value(): string {
    return this.#select.value
  }
  /** Replaces the choices and keeps the chosen one if it is still there */
  setOptions(options: readonly { value: string; label: string }[]): void {
    const { value } = this.#select
    this.#select.replaceChildren(...options.map((o) => new Option(o.label, o.value)))
    if (options.some((o) => o.value === value)) this.#select.value = value
    this.refresh()
  }
  refresh(): void {
    this.#button.textContent = this.#select.selectedOptions.item(0)?.textContent ?? ''
    this.#button.classList.toggle('set', this.#select.selectedIndex > 0)
  }

  #toggle(): void {
    const mine = Dropdown.#open?.owner === this
    Dropdown.close()
    if (!mine) this.#show()
  }
  #show(): void {
    const menu = document.createElement('div')
    menu.className = 'pop'
    menu.innerHTML = [...this.#select.options]
      .map((o, i) => `<div class="it ${o.selected ? 'on' : ''}" data-i="${i}">${escapeHtml(o.text)}</div>`)
      .join('')
    menu.onclick = (e) => this.#choose(targetOf(e, '.it'))
    document.body.append(menu)
    Dropdown.#open = { owner: this, menu }
    const button = this.#button.getBoundingClientRect(),
      below = button.bottom + 3,
      fits = below + menu.offsetHeight < innerHeight
    menu.style.minWidth = `${button.width}px`
    menu.style.left = `${button.left}px`
    menu.style.top = `${fits ? below : Math.max(8, button.top - 3 - menu.offsetHeight)}px`
  }
  #choose(item: HTMLElement | null): void {
    if (!item) return
    this.#select.selectedIndex = Number(item.dataset.i)
    Dropdown.close()
    this.refresh()
    this.#select.dispatchEvent(new Event('change'))
  }
}
