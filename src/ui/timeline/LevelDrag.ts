import type { App } from '#app/App'
import { clamp } from '#domain/math'
import type { LevelName, Levels } from '#domain/transitions'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'
import type { VolumeScale } from '#ui/timeline/VolumeScale'

const STEP = 0.05

/** A level of the shown band in a transition, at one of its ends or at the bass swap */
export class LevelDrag implements ClipDrag {
  readonly cursor = 'ns-resize'
  readonly #app: App
  readonly #levels: Levels
  readonly #name: LevelName
  readonly #scale: VolumeScale
  readonly #from: number

  constructor({ app, index, name, scale }: { app: App; index: number; name: LevelName; scale: VolumeScale }) {
    this.#app = app
    this.#levels = app.mix.clips[index].levels[app.band]
    this.#name = name
    this.#scale = scale
    this.#from = this.#levels[name]
  }
  move({ down }: DragStep): void {
    const level = clamp(this.#from + this.#scale.change(down), 0, 1)
    this.#levels[this.#name] = Math.round(level / STEP) * STEP
    this.#app.player.redraw()
  }
}
