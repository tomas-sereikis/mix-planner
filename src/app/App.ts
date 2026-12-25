import { AlikeTracks } from '#app/AlikeTracks'
import { Keyboard } from '#app/Keyboard'
import { MixDocument } from '#app/MixDocument'
import { Playback } from '#app/Playback'
import { TrackLibrary } from '#app/TrackLibrary'
import { ViewKeeper } from '#app/ViewKeeper'
import { AudioOutput } from '#audio/AudioOutput'
import { Audition } from '#audio/Audition'
import { Player } from '#audio/Player'
import { SoundCache } from '#audio/SoundCache'
import type { Clip } from '#domain/Clip'
import { type Edge, FASTEST, type Mix, type PlacedTempo, SLOWEST } from '#domain/Mix'
import { clamp } from '#domain/math'
import type { GridState, HistoryStep } from '#domain/SavedMix'
import { isPlayable, type Track } from '#domain/Track'
import { type LevelName, USUAL_LEVELS } from '#domain/transitions'
import { Api } from '#services/Api'
import type { MixView } from '#services/MixView'
import { Preferences } from '#services/Preferences'
import { LibraryBrowser } from '#ui/library/LibraryBrowser'
import { MixMenu } from '#ui/MixMenu'
import { MixTitle } from '#ui/MixTitle'
import { StatusLine } from '#ui/StatusLine'
import { TransitionBar } from '#ui/TransitionBar'
import { TransportBar } from '#ui/TransportBar'
import { BAND_STYLES, type ShownBand } from '#ui/timeline/bandStyles'
import { Timeline } from '#ui/timeline/Timeline'

/** ms between two looks at which tracks were measured meanwhile */
const MEASURED_EVERY = 2000

/** Owns every part and holds the commands; the views call these and are redrawn by them */
export class App {
  readonly api = new Api()
  readonly preferences = new Preferences()
  readonly status = new StatusLine()
  readonly library = new TrackLibrary(this.api)
  readonly document = new MixDocument({
    api: this.api,
    library: this.library,
    preferences: this.preferences,
    onError: (e) => this.status.error(e, true),
  })

  readonly #output = new AudioOutput()
  readonly sounds = new SoundCache(this.api, this.#output)
  readonly player = new Player(this.#output, this.sounds, {
    onState: () => this.#playerChanged(),
    onError: (e) => this.status.error(e),
  })
  readonly audition = new Audition(this.api, this.#output, {
    onState: () => this.browser.showListening(),
    onError: (e) => this.status.error(e),
  })
  readonly alike = new AlikeTracks(this.api, {
    onChange: () => this.browser.render(),
    onError: (e) => this.status.error(e),
  })
  readonly playback = new Playback({
    player: this.player,
    mix: () => this.mix,
    selected: () => this.selected,
    onMove: (playing) => this.showPlayhead(playing),
    onStart: () => this.timeline.followAgain(),
  })

  readonly transport = new TransportBar(this)
  readonly transition = new TransitionBar(this)
  readonly timeline = new Timeline(this)
  readonly browser = new LibraryBrowser(this)
  readonly title = new MixTitle(this)
  readonly menu = new MixMenu(this)
  readonly keyboard = new Keyboard(this)
  readonly #views = new ViewKeeper(this)

  /** Index of the clip whose transition is selected */
  selected = 1
  /** Which band the lines over the transitions show */
  band: ShownBand = 'volume'
  #follow = true
  #asking: ReturnType<typeof setTimeout> | undefined

  get mix(): Mix {
    return this.document.mix
  }
  /** Whether the view goes along with the playhead */
  get follow(): boolean {
    return this.#follow
  }
  set follow(on: boolean) {
    this.#follow = on
    this.preferences.follow = on
    this.timeline.followAgain()
  }
  /** The button: when the view was scrolled away from the playhead it first returns to it */
  toggleFollow(): void {
    if (this.#follow && this.timeline.away) this.timeline.followAgain()
    else this.follow = !this.#follow
  }

  async start(): Promise<void> {
    this.follow = this.preferences.follow
    this.timeline.setHeight(this.preferences.timelineHeight)
    try {
      const { selftest } = await this.#readLibrary(),
        mixes = await this.api.mixes(),
        last = mixes.find((m) => m.id === this.preferences.mix) ?? mixes.at(0)
      if (last) await this.openMix(last.id)
      else await this.newMix()
      if (selftest) void import('#app/SelfTest').then(({ SelfTest }) => new SelfTest(this).run())
    } catch (error) {
      this.status.error(error as Error, true)
      this.#opened()
    }
  }

  /* ---------- library ---------- */

  async reloadLibrary(): Promise<void> {
    try {
      await this.#readLibrary()
      this.refresh()
    } catch (error) {
      this.status.error(error as Error, true)
    }
  }
  async #readLibrary(): Promise<{ selftest: boolean }> {
    this.status.say('Reading the library…', true)
    const reply = await this.library.load()
    this.status.say(reply.note ?? '', !!reply.note)
    this.browser.libraryChanged()
    clearTimeout(this.#asking)
    if (reply.measuring) this.#askForMeasured()
    return reply
  }
  /** Tracks Traktor does not know get their tempo and key little by little */
  #askForMeasured(): void {
    this.#asking = setTimeout(() => {
      this.library.takeMeasured().then(
        (count) => {
          if (count || !this.library.measuring) this.browser.render()
          if (this.library.measuring) this.#askForMeasured()
        },
        (e: unknown) => this.status.error(e as Error)
      )
    }, MEASURED_EVERY)
  }
  async analyse(track: Track): Promise<void> {
    try {
      if (!(await this.library.analyse(track))) return
      this.mix.regrid(track)
      // Lengths may have changed under a playing mix
      void this.player.update(this.mix)
    } catch (error) {
      this.status.say(`${track.title}: ${(error as Error).message}`)
    }
    this.timeline.draw()
  }

  /* ---------- editing ---------- */

  /** Call after every finished edit. A mix that is playing plays on */
  changed(grid?: HistoryStep['grid']): void {
    this.document.commit(grid)
    this.refresh()
    void this.player.update(this.mix)
  }
  refresh(): void {
    this.select(this.selected)
    this.playback.head = Math.min(this.playback.head, this.mix.total)
    this.timeline.draw()
    this.browser.render()
    this.title.show()
    this.playback.warm()
  }
  select(j: number): void {
    this.selected = clamp(j, 1, Math.max(1, this.mix.clips.length - 1))
  }
  add(track: Track, at = this.mix.clips.length): void {
    if (!this.requirePlayable(track)) return
    const clip = this.mix.add(track, at)
    void this.analyse(track)
    if (!this.player.active && this.preferences.offerAfter === 'playhead') this.playback.head = clip.start
    this.#edited(at)
    this.timeline.reveal(clip.start)
  }
  /** The clip that what the list offers would follow */
  get goesAfter(): Clip | undefined {
    const { mix, playback, preferences } = this
    return preferences.offerAfter === 'last' ? mix.clips.at(-1) : mix.clipAt(playback.head)
  }
  /** Adds a track where the list looks at, and moves on to it so the next one is offered after it */
  addNext(track: Track): void {
    const after = this.goesAfter
    this.add(track, after ? this.mix.clips.indexOf(after) + 1 : 0)
  }
  /** A candidate for this mix, to decide later */
  toggleMaybe(track: Track): void {
    this.document.toggleMaybe(track)
    this.document.commit()
    this.title.show()
    this.browser.render()
  }
  /** Lists the tracks that sound like this one. The filters still hold */
  findAlike(track: Track): void {
    if (this.requirePlayable(track)) this.alike.find(track)
  }
  rate(track: Track, stars: number): void {
    track.stars = stars
    this.api.rate(track).catch((e: unknown) => this.status.error(e as Error))
    this.browser.render()
  }
  /** Never offers a track again, or offers it as before. What is in a mix stays there */
  hide(track: Track, hidden: boolean): void {
    track.hidden = hidden
    if (hidden && this.audition.track === track) this.audition.stop()
    this.api.hide(track).catch((e: unknown) => this.status.error(e as Error))
    this.browser.render()
  }
  /** Says why, when a track cannot be laid on the timeline */
  requirePlayable(track: Track): track is Track & { bpm: number } {
    if (isPlayable(track)) return true
    const why = this.library.measuring
      ? 'is still being analysed, try again in a moment'
      : 'has no tempo that could be found'
    this.status.say(`${track.title} ${why}`)
    return false
  }
  remove(j: number): void {
    this.mix.remove(j)
    this.#edited(this.selected)
  }
  move(j: number, by: number): void {
    this.#edited(this.mix.move(j, by))
  }
  /** Moves the 32 grid of clip j's track */
  shiftGrid(j: number, beats: number): void {
    const { track, grid } = this.mix.clips[j],
      state = (): GridState => {
        const { grid: anchor, phrases, confidence, corrected } = track
        return structuredClone({ grid: anchor, phrases, confidence, corrected })
      },
      before = state()
    grid.shift(beats)
    track.corrected = true
    this.mix.regrid(track)
    this.api.saveGrid(track).catch((e: unknown) => this.status.error(e as Error))
    this.changed({ file: track.file, before, after: state() })
  }
  /** Cuts at the playhead, by ear */
  cut(edge: Edge): void {
    if (!this.mix.clips.length) return
    const j = this.mix.cut(edge, this.playback.head)
    if (j < 0) {
      this.status.say('A track keeps at least 32 beats: move the playhead further')
      return
    }
    if (edge === 'start' && !this.player.playing) this.playback.head = this.mix.clips[j].start
    this.changed()
    this.timeline.reveal(this.playback.head)
  }
  setOverlap(bars: number): void {
    this.mix.setOverlap(this.selected, bars)
    this.changed()
  }
  /** Chooses what the lines over the transitions show and change */
  showBand(band: ShownBand): void {
    this.band = band
    this.timeline.draw()
  }
  /** Sets a level of a transition back to the usual one */
  resetLevel(j: number, name: LevelName): void {
    const { band } = this
    if (band === 'tempo') return
    this.mix.clips[j].levels[band][name] = USUAL_LEVELS[band][name]
    this.player.redraw()
    this.changed()
  }
  removeTempo(point: PlacedTempo): void {
    this.mix.removeTempo(point)
    this.changed()
  }
  /** The tempo at the start. Anything out of range returns to the tempo of the first track */
  setTempo(bpm: number): void {
    const { mix } = this,
      before = mix.bpm
    mix.tempo = bpm >= SLOWEST && bpm <= FASTEST ? Math.round(bpm * 100) / 100 : null
    mix.layout()
    this.playback.head *= before / mix.bpm
    this.document.commit()
    this.refresh()
    this.playback.updateSoon()
  }
  undo(): void {
    if (this.document.undo()) this.#restored()
  }
  redo(): void {
    if (this.document.redo()) this.#restored()
  }

  /* ---------- playing ---------- */

  previewTransition(): void {
    const start = Math.max(0, this.mix.clips[this.selected].start - 4 * this.mix.bar)
    this.playback.head = start
    this.timeline.reveal(start)
    this.playback.start()
  }
  /** For tests */
  mute(): void {
    this.#output.mute()
  }
  /** Quick listening takes over from the mix */
  listen(track: Track, place?: number): void {
    this.player.stop()
    void this.audition.play(track, place)
  }
  showPlayhead(playing = false): void {
    this.timeline.showPlayhead(playing)
    this.transport.showPosition()
    this.browser.followPlayhead()
  }

  /* ---------- mixes ---------- */

  async openMix(id: string): Promise<void> {
    this.player.stop()
    this.#views.leave()
    await this.document.open(id)
    const analysed = this.#restoredTracks(),
      view = this.#views.recall(id)
    this.#opened()
    if (view) {
      this.view = view
      // Until its tracks are analysed the mix may be a little longer or shorter: then once more, if nobody moved it
      const shown = JSON.stringify(this.view)
      void analysed.then(() => {
        if (this.document.id === id && JSON.stringify(this.view) === shown) this.view = view
      })
    } else this.timeline.fit()
    this.#views.arrive()
  }
  /** How the mix is looked at */
  get view(): MixView {
    const { timeline, playback, selected, band } = this
    return {
      scale: timeline.scale,
      scroll: timeline.element.scrollLeft,
      head: playback.head,
      selected,
      band,
      ...this.browser.state,
    }
  }
  set view(view: MixView) {
    this.playback.head = view.head
    this.select(view.selected)
    this.band = view.band in BAND_STYLES ? (view.band as ShownBand) : 'volume'
    this.browser.state = view
    this.timeline.restore(view)
  }
  async newMix(): Promise<void> {
    this.player.stop()
    this.#views.leave()
    await this.document.createNew()
    this.#opened()
    this.#views.arrive()
  }
  async duplicateMix(): Promise<void> {
    await this.document.duplicate()
    this.refresh()
  }
  async deleteMix(): Promise<void> {
    this.player.stop()
    await this.document.delete()
    this.#opened()
  }

  #opened(): void {
    this.playback.head = 0
    this.#show(1)
  }
  #restored(): void {
    void this.#restoredTracks()
    this.#show(this.selected)
    void this.player.update(this.mix)
  }
  #restoredTracks(): Promise<unknown> {
    const analysed = Promise.all(this.mix.clips.map((clip) => this.analyse(clip.track)))
    const { missing } = this.document
    if (missing.length)
      this.status.say(
        `${missing.length} track${missing.length > 1 ? 's are' : ' is'} not in the library: ${missing.map((m) => m.title).join(', ')}`,
        true
      )
    return analysed
  }
  #edited(select: number): void {
    this.selected = select
    this.browser.followMix()
    this.changed()
  }
  #show(select: number): void {
    this.selected = select
    this.browser.followMix()
    this.refresh()
  }
  #playerChanged(): void {
    if (this.player.active) this.audition.stop()
    this.playback.playerChanged()
    this.transport.showState()
  }
}
