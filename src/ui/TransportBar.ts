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
  readonly #tempo = byId<HTMLInputElement>('mbpm')

  constructor(app: App) {
    this.#app = app
    this.#play.onclick = () => app.playback.toggle()
    this.#follow.onclick = () => (app.follow = !app.follow)
    byId('cutl').onclick = () => app.cut('start')
    byId('cutr').onclick = () => app.cut('end')
    byId('bm').onclick = () => app.setTempo(app.mix.bpm - TEMPO_STEP)
    byId('bp').onclick = () => app.setTempo(app.mix.bpm + TEMPO_STEP)
    this.#tempoLine.onclick = () => app.showBand(app.band === 'tempo' ? 'volume' : 'tempo')
    this.#tempo.onfocus = () => this.#tempo.select()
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
  showFollow(on: boolean): void {
    this.#follow.classList.toggle('on', on)
  }
  /** Length and tempo of the mix */
  showMix(): void {
    const { mix } = this.#app,
      count = mix.clips.length
    this.#tempoLine.classList.toggle('on', this.#app.band === 'tempo')
    this.#summary.textContent = count ? `${plural(count, 'track')} · ${clock(mix.toClock(mix.total))}` : ''
    if (document.activeElement !== this.#tempo) this.#tempo.value = count || mix.tempo ? mix.bpm.toFixed(1) : ''
  }
  /** The time, and for each track being heard which 32 and beat it is at */
  showPosition(): void {
    const { mix } = this.#app,
      { head } = this.#app.playback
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
