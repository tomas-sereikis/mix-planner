import type { App } from '#app/App'
import type { Waveform } from '#app/TrackLibrary'
import type { Clip } from '#domain/Clip'
import { BANDS, type Band } from '#domain/transitions'
import { BAND_STYLES } from '#ui/timeline/bandStyles'
import { VolumeScale } from '#ui/timeline/VolumeScale'

const FONT = 'Helvetica Neue,sans-serif'
/** Low, mid, high: colour and share of the height. Painted over each other in this order */
const COLORS = [
  { color: '#2f6bff', height: 0.46 },
  { color: '#ff9a1f', height: 0.33 },
  { color: '#f4f4f4', height: 0.2 },
]

/** What is in view, in pixels of the timeline's content; `x`: where the clip begins */
export interface ClipView {
  readonly left: number
  readonly right: number
  readonly x: number
  /** Pixels a second */
  readonly scale: number
}
/** The canvas being painted, in its own pixels */
interface Picture {
  readonly context: CanvasRenderingContext2D
  readonly width: number
  readonly height: number
  /** Canvas pixels in a page pixel */
  readonly density: number
  /** Middle line of the waveform */
  readonly middle: number
  readonly clip: Clip
  readonly index: number
  /** Canvas pixels in a beat */
  readonly beat: number
  /** Track second at a canvas pixel, and the other way round */
  secondAt(x: number): number
  xOf(second: number): number
}

/** Paints the visible part of a clip: waveform with the EQ applied, beats, bars and the numbered 32s */
export class WaveformPainter {
  readonly #app: App

  constructor(app: App) {
    this.#app = app
  }

  paint(element: HTMLElement, index: number, view: ClipView): void {
    const { mix, library } = this.#app,
      clip = mix.clips[index],
      width = (clip.end - clip.start) * view.scale,
      from = Math.max(0, view.left - view.x),
      to = Math.min(width, view.right - view.x),
      canvas = element.querySelector('canvas')
    if (!canvas) return
    element.querySelector<HTMLElement>('.hd')?.style.setProperty('left', `${from}px`)
    element.querySelector<HTMLElement>('.ctl')?.style.setProperty('right', `${Math.max(0, width - to)}px`)
    if (to <= from) {
      canvas.width = 0
      return
    }
    canvas.style.left = `${from}px`
    canvas.style.width = `${to - from}px`
    const picture = this.#picture(canvas, index, { from, to, scale: view.scale })
    if (!picture) return
    this.#phrases(picture)
    const waveform = library.waveform(clip.track)
    if (!waveform) {
      this.#note(picture, clip.track.failed ? 'Could not read this file' : 'Analysing…')
      return
    }
    this.#waveform(picture, waveform)
    this.#beats(picture)
    this.#numbers(picture)
    this.#volumes(picture)
  }

  #picture(
    canvas: HTMLCanvasElement,
    index: number,
    part: { from: number; to: number; scale: number }
  ): Picture | null {
    const context = canvas.getContext('2d')
    if (!context) return null
    const { mix } = this.#app,
      clip = mix.clips[index],
      density = devicePixelRatio,
      rate = mix.rate(clip.track),
      width = Math.ceil((part.to - part.from) * density),
      height = Math.round(canvas.clientHeight * density)
    canvas.width = width
    canvas.height = height
    return {
      context,
      width,
      height,
      density,
      middle: height / 2 + 4 * density,
      clip,
      index,
      beat: (clip.grid.beat / rate) * part.scale * density,
      secondAt: (x) => clip.in + ((part.from + x / density) / part.scale) * rate,
      xOf: (second) => (((second - clip.in) / rate) * part.scale - part.from) * density,
    }
  }
  /** Every other 32 is a little lighter */
  #phrases({ context, clip, height, xOf }: Picture): void {
    const { phrases, beat } = clip.grid
    context.fillStyle = 'rgba(255,255,255,.055)'
    phrases.forEach((line, i) => {
      if (i % 2) context.fillRect(xOf(line), 0, xOf(phrases[i + 1] ?? line + 32 * beat) - xOf(line), height)
    })
  }
  #note({ context, density, middle }: Picture, text: string): void {
    context.fillStyle = '#777'
    context.font = `${11 * density}px ${FONT}`
    context.fillText(text, 8 * density, middle)
  }
  #waveform(picture: Picture, { fps, bands }: Waveform): void {
    const { context, width, height, middle, clip, index, secondAt } = picture,
      { mix } = this.#app,
      heights = COLORS.map(() => new Float32Array(width))
    for (let x = 0; x < width; x++) {
      const second = secondAt(x),
        gains = mix.gains(index, mix.toMix(clip, second)),
        from = second * fps,
        to = secondAt(x + 1) * fps
      for (let k = 0; k < bands.length; k++) {
        const level = (WaveformPainter.#level(bands[k], from, to) / 99) ** 1.3
        heights[k][x] = level * gains[k] * gains[3] * height * COLORS[k].height
      }
    }
    COLORS.forEach(({ color }, k) => {
      context.beginPath()
      context.moveTo(0, middle)
      for (let x = 0; x < width; x++) context.lineTo(x, middle - heights[k][x])
      for (let x = width - 1; x >= 0; x--) context.lineTo(x, middle + heights[k][x])
      context.closePath()
      context.fillStyle = color
      context.fill()
    })
  }
  /** Loudness between two places in a band: a mix of peak and average, or in between two frames when zoomed in */
  static #level(band: Uint8Array, from: number, to: number): number {
    const first = Math.floor(from)
    if (to - from < 1) return (band[first] || 0) * (1 - (from - first)) + (band[first + 1] || 0) * (from - first)
    const last = Math.max(first + 1, Math.floor(to))
    let peak = 0,
      sum = 0
    for (let i = Math.max(0, first); i < Math.min(last, band.length); i++) {
      sum += band[i]
      peak = Math.max(peak, band[i])
    }
    return peak * 0.4 + (sum / (last - first)) * 0.6
  }
  /** Lines for beats, bars and every 8 beats, as far as there is room for them */
  #beats(picture: Picture): void {
    const { clip, width, density, beat, secondAt } = picture,
      { grid, track } = clip,
      room = beat / density,
      [first, last] = [secondAt(0), secondAt(width)],
      origin = track.grid ?? 0,
      lines = Array.from(
        { length: room * 4 >= 7 ? Math.max(0, Math.ceil((last - first) / grid.beat) + 1) : 0 },
        (_, i) => Math.ceil((first - origin) / grid.beat) + i
      ),
      at = (k: number): number => origin + k * grid.beat
    if (room >= 9) this.#lines(picture, lines.filter((k) => k % 4).map(at), 'rgba(255,255,255,.1)')
    this.#lines(picture, lines.filter((k) => k % 4 === 0).map(at), 'rgba(255,255,255,.26)')
    if (room * 8 >= 12) this.#lines(picture, grid.lines(8), 'rgba(255,255,255,.42)')
  }
  #lines({ context, density, width, height, xOf }: Picture, seconds: readonly number[], color: string): void {
    context.fillStyle = color
    for (const x of seconds.map(xOf)) if (x >= 0 && x <= width) context.fillRect(x, 0, density, height)
  }
  /** The lines of the shown band over the transitions into and out of the clip */
  #volumes(picture: Picture): void {
    if (this.#app.band === 'tempo') return
    const { mix } = this.#app,
      { clip, index } = picture,
      next = mix.clips.at(index + 1)
    if (index && clip.overlap) this.#volume(picture, clip.start, clip.start + mix.overlapSeconds(clip))
    if (next?.overlap) this.#volume(picture, next.start, clip.end)
  }
  /** Between two mix seconds */
  #volume(picture: Picture, start: number, end: number): void {
    const { context, index, clip, width, height, density, secondAt, xOf } = picture,
      { mix } = this.#app,
      scale = new VolumeScale(height / density),
      from = Math.max(0, Math.ceil(xOf(mix.toTrack(clip, start)))),
      to = Math.min(width, Math.floor(xOf(mix.toTrack(clip, end))))
    if (to <= from) return
    const band = BANDS.indexOf(this.#app.band as Band),
      { color } = BAND_STYLES[this.#app.band]
    const line = new Path2D()
    for (let x = from; x <= to; x++)
      line.lineTo(x, scale.yOf(mix.gains(index, mix.toMix(clip, secondAt(x)))[band]) * density)
    const area = new Path2D(line)
    area.lineTo(to, scale.yOf(0) * density)
    area.lineTo(from, scale.yOf(0) * density)
    context.fillStyle = `${color}22`
    context.fill(area)
    context.strokeStyle = color
    context.lineWidth = 1.5 * density
    context.stroke(line)
  }
  #numbers({ context, clip, width, height, density, beat, xOf }: Picture): void {
    context.font = `700 ${10 * density}px ${FONT}`
    clip.grid.phrases.forEach((second, i) => {
      const x = xOf(second)
      if (x < -40 * density || x > width) return
      context.fillStyle = '#fff'
      context.fillRect(x - density / 2, 0, 2 * density, height)
      if ((beat * 32) / density < 20) return
      const number = String(i + 1)
      context.fillRect(x, 0, context.measureText(number).width + 6 * density, 13 * density)
      context.fillStyle = '#000'
      context.fillText(number, x + 3 * density, 10 * density)
    })
  }
}
