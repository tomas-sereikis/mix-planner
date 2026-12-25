import type { App } from '#app/App'
import { isPlayable, type PlayableTrack } from '#domain/Track'

const wait = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms))
async function until(condition: () => boolean, what: string): Promise<void> {
  const began = Date.now()
  while (!condition()) {
    if (Date.now() - began > 30_000) throw new Error(`timeout: ${what}`)
    await wait(50)
  }
}

/** Runs inside the built app when it is started with MIXPLANNER_SELFTEST=1 and its own MIXPLANNER_DATA folder */
export class SelfTest {
  readonly #app: App
  readonly #checks: Record<string, unknown> = {}
  readonly #errors: string[] = []

  constructor(app: App) {
    this.#app = app
  }

  async run(): Promise<void> {
    addEventListener('error', (e) => this.#errors.push(e.message))
    addEventListener('unhandledrejection', (e) => this.#errors.push(String(e.reason)))
    addEventListener('securitypolicyviolation', (e) => this.#errors.push(`CSP ${e.violatedDirective} ${e.blockedURI}`))
    this.#app.mute()
    try {
      await this.#arrange()
      await this.#covers()
      await this.#play()
      await this.#files()
      this.#look()
    } catch (error) {
      this.#errors.push((error as Error).message)
    }
    this.#app.timeline.fit()
    await this.#app.api.reportSelfTest({
      engine: navigator.userAgent,
      origin: location.href,
      checks: this.#checks,
      errors: this.#errors,
    })
  }

  async #arrange(): Promise<void> {
    const { library, mix } = this.#app
    this.#checks.library = library.size
    const good = (t: PlayableTrack): boolean =>
      t.bpm > 140 && t.bpm < 156 && !!t.key && !!t.grid && t.len > 150 && t.file.endsWith('.flac')
    for (const track of library.tracks.filter(isPlayable).filter(good).slice(0, 3)) this.#app.add(track)
    await until(() => mix.clips.every((c) => library.waveform(c.track)), 'analysis')
    this.#checks['on the 32'] = mix.clips.map((_, j) => (j ? mix.offBy(j) : 0))
  }
  async #covers(): Promise<void> {
    let shown = 0
    for (const track of this.#app.library.tracks.slice(0, 12)) {
      const image = new Image()
      image.src = this.#app.api.coverUrl(track)
      await image.decode().then(
        () => shown++,
        () => undefined
      )
    }
    this.#checks['covers of 12'] = shown
  }
  async #play(): Promise<void> {
    const { playback, player, audition, mix, library } = this.#app
    playback.seek(mix.clips[1].start - 2, true)
    await until(() => player.playing, 'playing')
    const head = playback.head,
      heard = player.position
    await wait(3000)
    // The picture stands still while the window is hidden, the sound may not
    this.#checks['played seconds in 3 s'] = Number((playback.head - head).toFixed(2))
    this.#checks['sound seconds in 3 s'] = Number((player.position - heard).toFixed(2))
    this.#checks.window = document.visibilityState
    this.#checks['decks sounding'] = player.run?.channels.size
    dispatchEvent(new KeyboardEvent('keydown', { key: ' ' }))
    this.#checks['space stops'] = !player.playing
    this.#app.listen(library.tracks[0])
    await until(() => audition.playing, 'listening')
    await wait(500)
    this.#checks.listen = audition.position > 1
    audition.stop()
  }
  async #files(): Promise<void> {
    const { api, document: file } = this.#app
    this.#app.changed()
    await file.flush()
    const [saved] = await api.mixes()
    this.#checks['saved tracks'] = saved.tracks
    this.#checks['opened tracks'] = (await api.mix(saved.id)).clips.length
  }
  #look(): void {
    const bar = document.getElementById('bar')
    this.#checks.styles = getComputedStyle(document.body).display === 'grid'
    this.#checks['pinch events'] = 'GestureEvent' in window
    this.#checks.fits = !!bar && bar.scrollWidth <= bar.clientWidth
  }
}
