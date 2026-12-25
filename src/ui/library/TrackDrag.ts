import type { App } from '#app/App'
import type { Track } from '#domain/Track'
import { escapeHtml } from '#ui/dom'

/** Pixels the mouse has to move before a press becomes a drag */
const THRESHOLD = 5

/** A track carried from the list to the timeline */
export class TrackDrag {
  readonly #app: App
  readonly #track: Track
  readonly #cover: string
  readonly #press: MouseEvent
  readonly #onClick: () => void
  #ghost: HTMLElement | null = null

  constructor({
    app,
    track,
    row,
    press,
    onClick,
  }: { app: App; track: Track; row: HTMLElement; press: MouseEvent; onClick: () => void }) {
    this.#app = app
    this.#track = track
    this.#cover = row.querySelector('.cv img')?.outerHTML ?? ''
    this.#press = press
    this.#onClick = onClick
    addEventListener('mousemove', this.#move)
    addEventListener('mouseup', this.#drop)
    addEventListener('keydown', this.#cancel, true)
  }

  readonly #move = ({ clientX, clientY }: MouseEvent): void => {
    if (!this.#ghost) {
      if (Math.hypot(clientX - this.#press.clientX, clientY - this.#press.clientY) < THRESHOLD) return
      if (!this.#app.requirePlayable(this.#track)) {
        this.#end()
        return
      }
      this.#ghost = this.#createGhost()
    }
    this.#ghost.style.transform = `translate(${clientX + 12}px,${clientY + 8}px)`
    const { timeline } = this.#app
    timeline.markDrop(timeline.dropPlace(clientX, clientY))
  }
  readonly #drop = ({ clientX, clientY }: MouseEvent): void => {
    const place = this.#ghost && this.#app.timeline.dropPlace(clientX, clientY),
      clicked = !this.#ghost
    this.#end()
    if (clicked) this.#onClick()
    else if (place) {
      this.#app.audition.stop()
      this.#app.add(this.#track, place.index)
    }
  }
  readonly #cancel = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') this.#end()
  }

  #end(): void {
    removeEventListener('mousemove', this.#move)
    removeEventListener('mouseup', this.#drop)
    removeEventListener('keydown', this.#cancel, true)
    this.#ghost?.remove()
    this.#app.timeline.markDrop(null)
  }
  #createGhost(): HTMLElement {
    const ghost = document.createElement('div')
    ghost.className = 'ghost'
    ghost.innerHTML = `${this.#cover}<b>${escapeHtml(this.#track.title)}</b><span>${escapeHtml(this.#track.artist)}</span>`
    document.body.append(ghost)
    return ghost
  }
}
