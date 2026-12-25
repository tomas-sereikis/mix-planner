import { escapeHtml, targetOf } from '#ui/dom'

/** A list to choose from; with `multiple` on the <select> several at once, where the first choice means all.
 * The hidden <select> keeps the value, the button and menu match the rest of the app */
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
  /** Everything chosen, for a list of several; none: all */
  get values(): string[] {
    return [...this.#select.selectedOptions].map((o) => o.value).filter(Boolean)
  }
  set values(values: readonly string[]) {
    for (const o of this.#select.options) o.selected = values.includes(o.value)
    this.refresh()
  }
  /** Chooses without telling anybody; a value that is not offered is left out */
  set value(value: string) {
    if ([...this.#select.options].some((o) => o.value === value)) this.#select.value = value
    this.refresh()
  }
  /** Replaces the choices and keeps the chosen one if it is still there */
  setOptions(options: readonly { value: string; label: string }[]): void {
    const chosen = [...this.#select.selectedOptions].map((o) => o.value)
    this.#select.replaceChildren(...options.map((o) => new Option(o.label, o.value)))
    if (this.#select.multiple) this.values = chosen
    else this.value = chosen[0] ?? ''
  }
  refresh(): void {
    const { selectedOptions, selectedIndex, options, multiple } = this.#select,
      chosen = [...selectedOptions].filter((o) => o.value || !multiple),
      [first] = chosen
    this.#button.textContent = `${(first ?? options.item(0))?.text ?? ''}${chosen.length > 1 ? ` +${chosen.length - 1}` : ''}`
    this.#button.title = chosen.length > 1 ? chosen.map((o) => o.text).join(', ') : ''
    this.#button.classList.toggle('set', selectedIndex > 0)
  }

  #toggle(): void {
    const mine = Dropdown.#open?.owner === this
    Dropdown.close()
    if (!mine) this.#show()
  }
  #show(): void {
    const menu = document.createElement('div')
    menu.className = 'pop'
    this.#fill(menu)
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
  #fill(menu: HTMLElement): void {
    const { options, multiple } = this.#select,
      all = multiple && !this.values.length
    menu.innerHTML = [...options]
      .map((o, i) => {
        const on = all ? !o.value : o.selected
        return `<div class="it ${on ? 'on' : ''}" data-i="${i}">${escapeHtml(o.text)}${multiple && on ? '<span>✓</span>' : ''}</div>`
      })
      .join('')
  }
  #choose(item: HTMLElement | null): void {
    if (!item) return
    const index = Number(item.dataset.i)
    if (this.#select.multiple) {
      const { value } = this.#select.options[index],
        others = this.values.filter((v) => v !== value)
      this.values = !value ? [] : this.values.includes(value) ? others : [...others, value]
      // Stays open for the next one
      if (Dropdown.#open) this.#fill(Dropdown.#open.menu)
    } else {
      this.#select.selectedIndex = index
      Dropdown.close()
      this.refresh()
    }
    this.#select.dispatchEvent(new Event('change'))
  }
}
