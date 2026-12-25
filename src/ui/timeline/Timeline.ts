import type { App } from '#app/App'
import type { Clip } from '#domain/Clip'
import { clamp } from '#domain/math'
import type { LevelName } from '#domain/transitions'
import { byId, clock, dropBrokenImages, followMouse } from '#ui/dom'
import { Follower } from '#ui/timeline/Follower'
import { TempoLane } from '#ui/timeline/TempoLane'
import { TimelineMouse } from '#ui/timeline/TimelineMouse'
import { TimelineTemplate } from '#ui/timeline/TimelineTemplate'
import { WaveformPainter } from '#ui/timeline/WaveformPainter'
import { type ZoomAnchor, ZoomGestures } from '#ui/timeline/ZoomGestures'

/** Space before the first second, in pixels */
const MARGIN = 16
const MIN_SCALE = 0.3,
  MAX_SCALE = 300,
  /** Fit does not enlarge a short mix beyond this */
  MAX_FIT_SCALE = 12
/** Pixels between two transitions that MIX OUT of one and MIX IN of the other need */
const ROOM_FOR_TIMES = 190
const RULER_STEPS = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600]
const ZOOM_STEP = 1.8
/** Pixels painted beyond both sides of the view, so that not every step of scrolling paints anew */
const SPARE = 500

/** Where a track dragged from the list would land */
export interface DropPlace {
  index: number
  x: number
}

/** The mix on two lanes, redrawn from the model. Only the visible part of a waveform is painted, so any zoom stays sharp */
export class Timeline {
  readonly element = byId('tl')
  /** Something is being dragged: the view does not run after the playhead meanwhile */
  dragging = false
  readonly #content = byId('tlIn')
  readonly #app: App
  readonly tempo: TempoLane
  readonly #template: TimelineTemplate
  readonly #painter: WaveformPainter
  readonly #follower: Follower
  /** Pixels a second */
  #scale = 4
  /** Where the view was last scrolled to by the program: anything else was the user */
  #scrolledTo = 0
  /** Pixels the picture is held aside by while a start is being cut */
  #shift = 0
  /** What of the content is painted, in its pixels */
  #painted = { left: 0, right: 0 }
  #frame = 0
  #drop: DropPlace | null = null

  constructor(app: App) {
    this.#app = app
    this.tempo = new TempoLane(app)
    this.#template = new TimelineTemplate(app, this.tempo)
    this.#painter = new WaveformPainter(app)
    this.#follower = new Follower(app, this.element)
    new ZoomGestures(this)
    new TimelineMouse(app, this, this.#content)
    this.element.addEventListener('scroll', () => this.#scrolled())
    byId('zi').onclick = () => this.zoom(ZOOM_STEP)
    byId('zo').onclick = () => this.zoom(1 / ZOOM_STEP)
    byId('zf').onclick = () => this.fit()
    byId('split').onmousedown = (e) => {
      e.preventDefault()
      const height = this.element.offsetHeight
      followMouse((move) => {
        this.setHeight(height + move.clientY - e.clientY)
        app.preferences.timelineHeight = this.element.offsetHeight
      })
    }
    addEventListener('resize', () => this.setHeight(this.element.offsetHeight))
  }

  /* ---------- places ---------- */

  get scale(): number {
    return this.#scale
  }
  /** Pixels from the left of the content */
  xOf(second: number): number {
    return MARGIN + second * this.#scale
  }
  secondAt(clientX: number): number {
    return (clientX - this.#content.getBoundingClientRect().left - MARGIN) / this.#scale
  }
  /** The user scrolled away from the playhead */
  get away(): boolean {
    return this.#follower.away
  }
  followAgain(): void {
    this.#follower.return()
    this.showPlayhead(true)
  }
  scrollTo(x: number): void {
    this.element.scrollLeft = x
    this.#scrolledTo = this.element.scrollLeft
  }
  /** Brings a mix second into view if it is not */
  reveal(second: number): void {
    const x = this.xOf(second) - this.element.scrollLeft
    if (x < 40 || x > this.element.clientWidth * 0.7) this.scrollTo(this.xOf(second) - 200)
  }
  setHeight(px: number): void {
    document.body.style.setProperty('--th', `${clamp(px, 150, Math.max(150, innerHeight - 220))}px`)
    this.draw()
  }

  /* ---------- zoom ---------- */

  zoom(by: number): void {
    this.zoomTo(this.#scale * by, this.anchorAt(this.element.clientWidth / 2))
  }
  fit(): void {
    const scale = (this.element.clientWidth - 60) / Math.max(60, this.#app.mix.total)
    this.#scale = clamp(scale, MIN_SCALE, MAX_FIT_SCALE)
    this.draw()
    this.scrollTo(0)
  }
  /** Zoom and place, as they were left */
  restore({ scale, scroll }: { scale: number; scroll: number }): void {
    this.#scale = clamp(scale, MIN_SCALE, MAX_SCALE)
    this.draw()
    this.scrollTo(scroll)
  }
  /** What stays in place while zooming: the playhead when it is followed, else what is `x` pixels into the view */
  anchorAt(x: number): ZoomAnchor {
    const { follow, player, playback } = this.#app,
      following = follow && !this.away && player.playing,
      head = this.xOf(playback.head) - this.element.scrollLeft
    if (following && head >= 0 && head <= this.element.clientWidth) return { second: null, x: head }
    return { second: (this.element.scrollLeft + x - MARGIN) / this.#scale, x }
  }
  zoomTo(scale: number, { second, x }: ZoomAnchor): void {
    this.#scale = clamp(scale, MIN_SCALE, MAX_SCALE)
    this.place()
    this.scrollTo(this.xOf(second ?? this.#app.playback.head) - x)
    this.repaint()
    this.showPlayhead()
  }

  /* ---------- drawing ---------- */

  draw(): void {
    const { mix } = this.#app
    this.#content.innerHTML = mix.clips.length
      ? this.#template.mix(this.element.clientHeight) + this.#dropMark()
      : this.#template.empty(this.element.clientWidth)
    dropBrokenImages(this.#content)
    this.place()
    this.repaint()
    this.#app.transition.render()
    this.#app.transport.showMix()
    this.#app.showPlayhead()
  }
  /** Everything that depends on the zoom. The elements stay, so zooming neither flickers nor loses the gesture */
  place(): void {
    const { mix } = this.#app
    this.#content.style.width = `${Math.max(this.element.clientWidth, this.xOf(mix.total) + 200)}px`
    if (!mix.clips.length) return
    this.#placeRuler()
    const tempo = this.#content.querySelector<HTMLElement>('#tempo')
    if (tempo) this.tempo.place(tempo, (second) => this.xOf(second), this.dragging)
    this.#each('.clip', (element, clip) => this.#put(element, clip.start, clip.end - clip.start))
    this.#each('.ov', (element, clip, j) => {
      this.#put(element, clip.start, mix.overlapSeconds(clip))
      const last = j > 1 ? mix.clips[j - 2].end : 0,
        next = mix.clips.at(j + 1)?.start ?? Number.POSITIVE_INFINITY
      element.classList.toggle('no-in', (clip.start - last) * this.#scale < ROOM_FOR_TIMES)
      element.classList.toggle('no-out', (next - mix.clips[j - 1].end) * this.#scale < ROOM_FOR_TIMES)
    })
    this.#each('.lv', (element, clip) => {
      const share = { inFrom: 0, inLevel: clip.swap, outLevel: clip.swap, outTo: 1 }[element.dataset.level as LevelName]
      this.#put(element, clip.start + share * mix.overlapSeconds(clip))
    })
    this.#each('.sw', (element, clip) => this.#put(element, clip.start + clip.swap * mix.overlapSeconds(clip)))
  }
  repaint(): void {
    const { left, right } = this.#view
    this.#painted = { left: left - SPARE, right: right + SPARE }
    this.#each('.clip', (element, clip, j) =>
      this.#painter.paint(element, j, { ...this.#painted, scale: this.#scale, x: this.xOf(clip.start) })
    )
    this.#placeLabels()
  }
  showPlayhead(playing = false): void {
    const { playback } = this.#app,
      x = this.xOf(playback.head),
      line = this.#content.querySelector<HTMLElement>('#ph')
    if (line) {
      const { mix } = this.#app
      line.style.left = `${x}px`
      line.dataset.bpm = mix.tempoPoints.length ? mix.bpmAt(playback.head).toFixed(1) : ''
    }
    if (!playing || this.dragging) return
    const next = this.#follower.next(x)
    if (next !== null) this.scrollTo(next)
  }
  /** Holds the picture aside, so that the sound under a cut stays where it is on the screen */
  holdAside(px: number): void {
    this.#shift = px
    this.#content.style.transform = px ? `translateX(${px}px)` : ''
  }
  /** Lets go of it without a jump */
  release(): void {
    const px = this.#shift
    this.holdAside(0)
    this.draw()
    this.scrollTo(this.element.scrollLeft - px)
  }

  /* ---------- dropping from the list ---------- */

  /** null: the pointer is not over the timeline */
  dropPlace(clientX: number, clientY: number): DropPlace | null {
    const { left, right, top, bottom } = this.element.getBoundingClientRect(),
      { clips } = this.#app.mix
    if (clientX < left || clientX > right || clientY < top || clientY > bottom) return null
    if (!clips.length) return { index: 0, x: MARGIN }
    const second = this.secondAt(clientX),
      found = clips.findIndex((c) => second < (c.start + c.end) / 2),
      index = found < 0 ? clips.length : found,
      before = index ? clips[index - 1].end : 0,
      after = index && index < clips.length ? clips[index].start : before
    return { index, x: this.xOf((before + after) / 2) }
  }
  markDrop(place: DropPlace | null): void {
    this.#drop = place
    this.#content.querySelector('.drop')?.remove()
    this.element.classList.toggle('over', !!place)
    this.#content.insertAdjacentHTML('beforeend', this.#dropMark())
  }

  #dropMark(): string {
    return this.#drop ? `<div class="drop" style="left:${this.#drop.x}px"></div>` : ''
  }
  #placeRuler(): void {
    const { mix } = this.#app,
      // Real time: where the tempo changes the marks stand closer or wider
      total = mix.toClock(mix.total),
      step = RULER_STEPS.find((s) => s * this.#scale >= 70) ?? 600
    let marks = ''
    for (let s = 0; s <= total + step; s += step)
      marks += `<span style="left:${this.xOf(mix.fromClock(s))}px">${clock(s)}</span>`
    byId('ruler').innerHTML = marks
  }
  #put(element: HTMLElement, start: number, length?: number): void {
    element.style.left = `${this.xOf(start)}px`
    if (length !== undefined) element.style.width = `${length * this.#scale}px`
  }
  #each(selector: string, act: (element: HTMLElement, clip: Clip, j: number) => void): void {
    this.#content.querySelectorAll<HTMLElement>(selector).forEach((element) => {
      const j = Number(element.dataset.j)
      act(element, this.#app.mix.clips[j], j)
    })
  }
  #scrolled(): void {
    if (Math.abs(this.element.scrollLeft - this.#scrolledTo) > 2) this.#follower.leave()
    this.#frame ||= requestAnimationFrame(() => {
      this.#frame = 0
      const { left, right } = this.#view
      if (left < this.#painted.left || right > this.#painted.right) this.repaint()
      else this.#placeLabels()
    })
  }
  /** The part of the content on the screen */
  get #view(): { left: number; right: number } {
    const left = this.element.scrollLeft - this.#shift
    return { left, right: left + this.element.clientWidth }
  }
  /** Name and buttons of a clip stay on the screen while any of it does */
  #placeLabels(): void {
    const { left, right } = this.#view
    this.#each('.clip', (element, clip) => {
      const x = this.xOf(clip.start),
        width = (clip.end - clip.start) * this.#scale
      element.querySelector<HTMLElement>('.hd')?.style.setProperty('left', `${Math.max(0, left - x)}px`)
      element.querySelector<HTMLElement>('.ctl')?.style.setProperty('right', `${Math.max(0, width - right + x)}px`)
    })
  }
}
