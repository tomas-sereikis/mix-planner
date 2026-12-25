import type { App } from '#app/App'
import { byId } from '#ui/dom'

/** The name of the open mix, SAVE, undo and redo. Edits save themselves; this is where a mix gets its name */
export class MixTitle {
  readonly #app: App
  readonly #name = byId<HTMLInputElement>('mixname')
  readonly #save = byId('save')
  readonly #undo = byId<HTMLButtonElement>('undo')
  readonly #redo = byId<HTMLButtonElement>('redo')

  constructor(app: App) {
    this.#app = app
    this.#save.onclick = () => this.save()
    this.#undo.onclick = () => app.undo()
    this.#redo.onclick = () => app.redo()
    this.#name.onfocus = () => this.#name.select()
    this.#name.onchange = () => this.#rename()
    this.#name.onkeydown = (e) => {
      if (e.key === 'Escape') this.show()
      if (e.key === 'Enter') this.#name.blur()
    }
  }

  /** A mix without a name asks for one first */
  save(): void {
    const { document: file, status } = this.#app
    if (file.untitled) {
      this.#name.focus()
      status.say('Type a name for the mix and press Enter')
      return
    }
    void file.save().then((saved) => saved && status.say(`Saved as “${file.name}”`))
  }
  show(): void {
    const { untitled, name, canUndo, canRedo } = this.#app.document
    this.#undo.disabled = !canUndo
    this.#redo.disabled = !canRedo
    this.#name.value = untitled ? '' : name
    this.#save.textContent = untitled ? 'SAVE' : 'SAVED ✓'
    this.#save.classList.toggle('on', untitled)
  }

  #rename(): void {
    this.#app.document.name = this.#name.value
    this.#app.changed()
    if (!this.#app.document.untitled) this.save()
  }
}
