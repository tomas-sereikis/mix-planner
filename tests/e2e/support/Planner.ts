import type { Locator, Page } from '@playwright/test'

export type Point = { x: number; y: number }
type Drag = { by: number; down?: number; keys?: string }

/** The window as a user has it: what can be done in it, and what state it is in */
export class Planner {
  readonly page: Page
  readonly errors: string[] = []

  constructor(page: Page) {
    this.page = page
    page.on('pageerror', (e) => this.errors.push(e.message))
    page.on('console', (m) => m.type() === 'error' && !m.text().includes('404') && this.errors.push(m.text()))
  }

  async open(url: string): Promise<void> {
    await this.page.goto(url)
    await this.page.waitForFunction(() => globalThis.mixPlanner?.library.size > 0, null, { timeout: 60_000 })
    await this.page.waitForFunction(() => document.querySelector('#blank,.clip'))
    await this.page.evaluate(() => mixPlanner.mute())
  }
  /** Puts tracks into the mix by a part of their file name */
  async arrange(...names: string[]): Promise<void> {
    await this.page.evaluate((wanted) => {
      for (const name of wanted) {
        const track = mixPlanner.library.tracks.find((t) => t.file.toLowerCase().includes(name))
        if (!track) throw new Error(`${name} is not in the library`)
        mixPlanner.add(track)
      }
    }, names)
    await this.analysed()
  }
  async analysed(): Promise<void> {
    await this.page.waitForFunction(
      () => mixPlanner.mix.clips.every((c) => mixPlanner.library.waveform(c.track)),
      null,
      {
        timeout: 60_000,
      }
    )
  }
  async playing(): Promise<void> {
    await this.page.waitForFunction(() => mixPlanner.player.playing, null, { timeout: 30_000 })
  }
  async listening(): Promise<void> {
    await this.page.waitForFunction(() => mixPlanner.audition.playing, null, { timeout: 30_000 })
  }
  state() {
    return this.page.evaluate(() => {
      const { mix, player, playback, audition, document: file, follow } = mixPlanner
      return {
        name: file.name,
        bpm: mix.bpm,
        bar: mix.bar,
        total: mix.total,
        head: playback.head,
        playing: player.playing,
        listening: !!audition.track,
        follow,
        titles: mix.clips.map((c) => c.track.title),
        clips: mix.clips.map((c, j) => ({
          start: c.start,
          end: c.end,
          in: c.in,
          out: c.out,
          overlap: c.overlap,
          swap: c.swap,
          inFrom: c.inFrom,
          inLevel: c.inLevel,
          outLevel: c.outLevel,
          outTo: c.outTo,
          off: j ? mix.offBy(j) : 0,
        })),
      }
    })
  }
  scale(): Promise<number> {
    return this.page.evaluate(() => mixPlanner.timeline.scale)
  }
  /** Puts the playhead a share 0..1 into a clip */
  async headInto(index: number, share: number): Promise<void> {
    await this.page.evaluate(
      ([j, part]) => {
        const { start, end } = mixPlanner.mix.clips[j]
        mixPlanner.playback.head = start + part * (end - start)
        mixPlanner.showPlayhead()
      },
      [index, share] as const
    )
  }

  clip(index: number): Locator {
    return this.page.locator(`.clip[data-j="${index}"]`)
  }
  async box(target: Locator | string) {
    const locator = typeof target === 'string' ? this.page.locator(target).first() : target
    const box = await locator.boundingBox()
    if (!box) throw new Error(`${target} is not visible`)
    return box
  }
  async middle(target: Locator | string): Promise<Point> {
    const { x, y, width, height } = await this.box(target)
    return { x: x + width / 2, y: y + height * 0.6 }
  }
  async drag(from: Point, { by, down = 0, keys }: Drag): Promise<void> {
    if (keys) await this.page.keyboard.down(keys)
    await this.page.mouse.move(from.x, from.y)
    await this.page.mouse.down()
    await this.page.mouse.move(from.x + by, from.y + down, { steps: 6 })
    await this.page.mouse.up()
    if (keys) await this.page.keyboard.up(keys)
  }
  /** Buttons of a clip show only under the pointer */
  async pressOnClip(index: number, button: string): Promise<void> {
    const { x, y, width } = await this.box(this.clip(index))
    await this.page.mouse.move(x + Math.min(120, width / 3), y + 60)
    await this.clip(index).locator(button).click()
  }
  async search(text: string): Promise<void> {
    await this.page.fill('#q', text)
    await this.page.locator('#q').blur()
  }
  /** Carries the first track found to a place in the window; tells whether it showed where it would land */
  async dragFromList(text: string, to: Point): Promise<boolean> {
    await this.search(text)
    const { x, y } = await this.box('#rows .ta')
    await this.page.mouse.move(x + 60, y + 15)
    await this.page.mouse.down()
    await this.page.mouse.move(x + 90, y - 30, { steps: 3 })
    await this.page.mouse.move(to.x, to.y, { steps: 6 })
    const marked = (await this.page.locator('.ghost').count()) + (await this.page.locator('.drop').count())
    await this.page.mouse.up()
    await this.search('')
    return marked === 2
  }
  async setTempo(text: string): Promise<void> {
    await this.page.fill('#mbpm', text)
    await this.page.keyboard.press('Enter')
  }
}
