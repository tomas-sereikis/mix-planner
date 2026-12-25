/** An element of index.html; a missing one is a mistake in the code, not something to handle */
export function byId<T extends HTMLElement = HTMLElement>(id: string): T {
  const element = document.getElementById(id)
  if (!element) throw new Error(`#${id} is not on the page`)
  return element as T
}
export const escapeHtml = (text: string): string => text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)
/** 65.2 → "1:05" */
export const clock = (seconds: number): string =>
  `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`
export const plural = (count: number, word: string): string => `${count} ${word}${count === 1 ? '' : 's'}`

/** The closest matching element of what was pressed */
export const targetOf = (event: Event, selector: string): HTMLElement | null =>
  event.target instanceof Element ? event.target.closest<HTMLElement>(selector) : null

export const blurFocused = (): void => {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
}
/** Covers that do not exist leave no broken picture behind */
export const dropBrokenImages = (parent: HTMLElement): void =>
  parent.querySelectorAll('img').forEach((image) => {
    image.onerror = () => image.remove()
  })

/** Follows the pressed mouse until it is released */
export function followMouse(onMove: (event: MouseEvent) => void, onUp?: (event: MouseEvent) => void): void {
  const up = (event: MouseEvent): void => {
    removeEventListener('mousemove', onMove)
    removeEventListener('mouseup', up)
    onUp?.(event)
  }
  addEventListener('mousemove', onMove)
  addEventListener('mouseup', up)
}
