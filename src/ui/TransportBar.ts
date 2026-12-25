import type { App } from '#app/App'
import { byId, clock, plural } from '#ui/dom'

const TEMPO_STEP = 0.5

/** Playing, cutting, the playhead's place and the master tempo */
export class TransportBar {
  readonly #app: App
  readonly #play = byId('play')
  readonly #follow = byId('follow')
  readonly #time = byId('time')
  readonly #decks = byId('pos')
  readonly #summary = byId('mixinfo')
  readonly #tempoLine = byId('tempoline')
  readonly #slower = byId<HTMLButtonElement>('bm')
  readonly #faster = byId<HTMLButtonElement>('bp')
  readonly #tempo = byId<HTMLInputElement>('mbpm')

  constructor(app: App) {
    this.#app = app
    this.#play.onclick = () => app.playback.toggle()
    this.#follow.onclick = () => app.toggleFollow()
    byId('cutl').onclick = () => app.cut('start')
    byId('cutr').onclick = () => app.cut('end')
    this.#slower.onclick = () => app.setTempo(app.mix.bpm - TEMPO_STEP)
    this.#faster.onclick = () => app.setTempo(app.mix.bpm + TEMPO_STEP)
    this.#tempoLine.onclick = () => app.showBand(app.band === 'tempo' ? 'volume' : 'tempo')
    this.#tempo.onfocus = () => {
      // With a tempo line it only shows the tempo; the line is where it is changed
      if (this.#tempo.readOnly) {
        this.#tempo.blur()
        app.showBand('tempo')
      } else this.#tempo.select()
    }
    this.#tempo.onkeydown = (e) => {
      if (e.key === 'Enter') this.#tempo.blur()
    }
    this.#tempo.onchange = () => {
      const bpm = parseFloat(this.#tempo.value.replace(',', '.'))
      this.#tempo.blur()
      app.setTempo(bpm)
    }
  }

  showState(): void {
    const { loading, playing } = this.#app.player
    this.#play.textContent = loading ? '…' : playing ? '■' : '▶'
    this.#play.classList.toggle('go', playing)
  }
  showFollow(): void {
    const { follow, timeline } = this.#app
    this.#follow.classList.toggle('on', follow && !timeline.away)
    this.#follow.classList.toggle('away', follow && timeline.away)
  }
  /** Length and tempo of the mix */
  showMix(): void {
    const { mix } = this.#app,
      count = mix.clips.length
    this.#tempoLine.classList.toggle('on', this.#app.band === 'tempo')
    this.#summary.textContent = count ? `${plural(count, 'track')} · ${clock(mix.toClock(mix.total))}` : ''
    const byLine = mix.tempoPoints.length > 0
    this.#tempo.readOnly = byLine
    this.#slower.disabled = byLine
    this.#faster.disabled = byLine
    this.#tempo.title = byLine
      ? 'Tempo at the playhead. It is changed on the tempo line'
      : 'Mix tempo: type a value and press Enter. Empty = tempo of the first track'
    this.#showTempo()
  }
  #showTempo(): void {
    const { mix, playback } = this.#app
    if (document.activeElement === this.#tempo) return
    this.#tempo.value = mix.clips.length || mix.tempo ? mix.bpmAt(playback.head).toFixed(1) : ''
  }
  /** The time, and for each track being heard which 32 and beat it is at */
  showPosition(): void {
    const { mix } = this.#app,
      { head } = this.#app.playback
    if (mix.tempoPoints.length) this.#showTempo()
    const time = mix.toClock(head)
    this.#time.textContent = `${clock(time)}.${Math.floor((time * 10) % 10)}`
    const deck = (j: number): string => {
      const clip = mix.clips[j],
        { phrase, beat } = clip.grid.position(mix.toTrack(clip, head)),
        name = j % 2 ? 'B' : 'A'
      return `<span class="pp num" style="--c:var(--${name})" title="32 number ${phrase}, beat ${beat + 1}"><b>${name}</b><span class="tr"><i style="width:${((beat + 1) / 32) * 100}%"></i></span><span class="n">${phrase} · ${beat + 1}</span></span>`
    }
    this.#decks.innerHTML = [...mix.clips.keys()]
      .filter((j) => head >= mix.clips[j].start - 0.001 && head < mix.clips[j].end)
      .sort((a, b) => (a % 2) - (b % 2))
      .map(deck)
      .join('')
  }
}
