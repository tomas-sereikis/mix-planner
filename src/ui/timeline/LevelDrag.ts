import type { App } from '#app/App'
import { clamp } from '#domain/math'
import { type LevelName, levelOf } from '#domain/transitions'
import type { ClipDrag, DragStep } from '#ui/timeline/ClipDrag'
import type { VolumeScale } from '#ui/timeline/VolumeScale'

const STEP = 0.05

/** A volume of a transition: where the incoming track starts, what it rises to, or what the outgoing one falls from */
export class LevelDrag implements ClipDrag {
  readonly cursor = 'ns-resize'
  readonly keepsPlaying = true
  readonly #app: App
  readonly #index: number
  readonly #name: LevelName
  readonly #scale: VolumeScale
  readonly #from: number

  constructor({ app, index, name, scale }: { app: App; index: number; name: LevelName; scale: VolumeScale }) {
    this.#app = app
    this.#index = index
    this.#name = name
    this.#scale = scale
    this.#from = levelOf(app.mix.clips[index], name)
  }
  move({ down }: DragStep): void {
    const level = clamp(this.#from + this.#scale.change(down), 0, 1)
    this.#app.mix.clips[this.#index][this.#name] = Math.round(level / STEP) * STEP
    this.#app.player.redraw()
  }
  finish(): void {
    /* nothing to put right */
  }
}
