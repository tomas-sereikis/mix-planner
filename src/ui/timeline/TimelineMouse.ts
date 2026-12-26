import type { App } from '#app/App'
import type { PlacedTempo } from '#domain/Mix'
import type { LevelName } from '#domain/transitions'
import { blurFocused, followMouse, targetOf } from '#ui/dom'
import type { ClipDrag } from '#ui/timeline/ClipDrag'
import { LevelDrag } from '#ui/timeline/LevelDrag'
import { SlideDrag } from '#ui/timeline/SlideDrag'
import { SwapDrag } from '#ui/timeline/SwapDrag'
import { TempoDrag } from '#ui/timeline/TempoDrag'
import type { Timeline } from '#ui/timeline/Timeline'
import { TrimDrag } from '#ui/timeline/TrimDrag'
import { VolumeScale } from '#ui/timeline/VolumeScale'

/** Pixels the mouse may move and still be a click */
const CLICK = 3
const DOUBLE_CLICK = 350

/** One entry for every press on the timeline: buttons, edges, slides, the swap line, and plain clicks */
export class TimelineMouse {
  readonly #app: App
  readonly #timeline: Timeline
  #lastClick = -Infinity

  constructor(app: App, timeline: Timeline, content: HTMLElement) {
    this.#app = app
    this.#timeline = timeline
    content.addEventListener('mousedown', (e) => this.#press(e))
  }

  #press(event: MouseEvent): void {
    if (event.button || !this.#app.mix.clips.length) return
    event.preventDefault()
    blurFocused()
    const owner = targetOf(event, '[data-j]'),
      index = owner ? Number(owner.dataset.j) : -1,
      button = targetOf(event, 'u')
    if (button) button.onclick = () => this.#act(button, index, event.shiftKey)
    else if (targetOf(event, '#ruler')) this.#scrub(event)
    else this.#hold(event, index)
  }
  #act(button: HTMLElement, index: number, shift: boolean): void {
    const { mv: places, n: direction, key } = button.dataset
    if (places) this.#app.move(index, Number(places))
    else if (direction) this.#app.shiftGrid(index, Number(direction) * (shift ? 1 : 4))
    else if (key) this.#app.browser.showKey(key)
    else if ('alike' in button.dataset) this.#app.findAlike(this.#app.mix.clips[index].track)
    else this.#app.remove(index)
  }
  #scrub(event: MouseEvent): void {
    const { playback } = this.#app,
      play = this.#isDouble(event),
      second = (at: MouseEvent): number => this.#timeline.secondAt(at.clientX)
    playback.scrub(second(event))
    followMouse(
      (move) => playback.scrub(second(move)),
      (up) => playback.seek(second(up), play)
    )
  }
  /** A press that becomes a drag once the mouse moves, and is a click otherwise */
  #hold(event: MouseEvent, index: number): void {
    const { mix } = this.#app,
      placed = this.#tempoAt(event),
      drag: ClipDrag | null = placed ? new TempoDrag(mix, this.#timeline.tempo, placed) : this.#dragFor(event, index),
      grip = targetOf(event, '.tm,.sw,.lv,.tp,.hit')
    let dragging = false
    followMouse(
      (move) => {
        const [right, down] = [move.clientX - event.clientX, move.clientY - event.clientY]
        if (!drag || (!dragging && Math.hypot(right, down) <= CLICK)) return
        if (!dragging) this.#begin(drag, index)
        dragging = true
        drag.move({ seconds: right / this.#timeline.scale, down, coarse: move.shiftKey })
        this.#timeline.draw()
      },
      (up) => {
        if (dragging) {
          document.body.style.cursor = ''
          this.#timeline.dragging = false
          drag?.finish?.()
          this.#app.changed()
        } else if (grip && placed) this.#touchTempo(up, grip, placed)
        else if (grip) this.#touchLevel(up, grip, index)
        else this.#click(up, index)
      }
    )
  }
  /** A point pressed and let go in its place */
  #touchTempo(up: MouseEvent, grip: HTMLElement, placed: PlacedTempo): void {
    if (grip.matches('[data-start]')) {
      // The start needs no point of its own until it is changed
      this.#app.mix.removeTempo(placed)
      this.#timeline.draw()
    } else if (grip.matches('.hit')) this.#app.changed()
    else if (this.#isDouble(up)) this.#app.removeTempo(placed)
  }
  #touchLevel(up: MouseEvent, { dataset }: HTMLElement, index: number): void {
    if (dataset.level && this.#isDouble(up)) this.#app.resetLevel(index, dataset.level as LevelName)
  }
  /** The point pressed; a press on the line makes a new one there */
  #tempoAt(event: MouseEvent): PlacedTempo | undefined {
    const { mix } = this.#app,
      index = targetOf(event, '.tp')?.dataset.point
    if (index !== undefined) return mix.tempoPoints[Number(index)]
    const start = targetOf(event, '[data-start]')
    if (!start && !targetOf(event, '.hit')) return undefined
    const placed = mix.addTempo(start ? 0 : this.#timeline.secondAt(event.clientX))
    this.#timeline.draw()
    return placed
  }
  #dragFor(event: MouseEvent, index: number): ClipDrag | null {
    const { mix, band } = this.#app,
      edge = targetOf(event, '.tm'),
      level = targetOf(event, '.lv')
    if (level && band !== 'tempo') {
      const { level: name, lane } = level.dataset,
        { levels } = mix.clips[index]
      return new LevelDrag({
        app: this.#app,
        levels: levels[band],
        name: name as LevelName,
        scale: new VolumeScale(Number(lane)),
      })
    }
    if (targetOf(event, '.sw')) return new SwapDrag(this.#app, index)
    if (edge) return new TrimDrag({ mix, timeline: this.#timeline, index, edge: edge.matches('.l') ? 'start' : 'end' })
    return index > 0 && targetOf(event, '.clip') ? new SlideDrag(mix, index) : null
  }
  #begin(drag: ClipDrag, index: number): void {
    this.#timeline.dragging = true
    if (index > 0) this.#app.selected = index
    document.body.style.cursor = drag.cursor
  }
  #click(event: MouseEvent, index: number): void {
    const second = this.#timeline.secondAt(event.clientX)
    if (index >= 0) this.#app.select(index)
    this.#timeline.draw()
    this.#app.playback.seek(second, this.#isDouble(event))
  }
  #isDouble({ timeStamp }: MouseEvent): boolean {
    const double = timeStamp - this.#lastClick < DOUBLE_CLICK
    this.#lastClick = double ? -Infinity : timeStamp
    return double
  }
}
