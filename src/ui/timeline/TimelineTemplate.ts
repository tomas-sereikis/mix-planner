import type { App } from '#app/App'
import type { Clip } from '#domain/Clip'
import { relate } from '#domain/keys'
import { type Band, type LevelName, USUAL_LEVELS } from '#domain/transitions'
import { clock, escapeHtml } from '#ui/dom'
import { KEY_TONES } from '#ui/keyTones'
import { BAND_STYLES } from '#ui/timeline/bandStyles'
import type { TempoLane } from '#ui/timeline/TempoLane'
import { VolumeScale } from '#ui/timeline/VolumeScale'

const RULER = 24,
  /** Between the lanes, where the key and the 32s of a transition are shown */
  GAP = 20,
  FOOT = 12,
  /** Title line of a clip, above its waveform */
  HEADER = 20,
  MIN_LANE = 40
/** Below this confidence the 32s are marked as unsure */
const UNSURE = 0.25

interface LevelHandle {
  j: number
  lane: number
  name: LevelName
  band: Band
  level: number
}
const LEVELS: readonly LevelName[] = ['inFrom', 'inLevel', 'outLevel', 'outTo']
const LEVEL_TITLES: Record<LevelName, string> = {
  inFrom: 'where MIX IN starts',
  inLevel: 'what MIX IN reaches before the drop; full from there',
  outLevel: 'what MIX OUT falls to at the drop',
  outTo: 'where MIX OUT ends',
}

/** The elements of the timeline as HTML; Timeline.place() then puts them where they belong */
export class TimelineTemplate {
  readonly #app: App
  readonly #tempo: TempoLane

  constructor(app: App, tempo: TempoLane) {
    this.#app = app
    this.#tempo = tempo
  }

  empty(width: number): string {
    return `<div id="blank" style="width:${width}px">Drag a track here from the list below, or select it and press Enter.<br>After the first track the list shows what fits next.</div><div id="ph" hidden></div>`
  }
  mix(height: number): string {
    const { clips } = this.#app.mix,
      lane = Math.max(MIN_LANE, (height - RULER - GAP - FOOT) / 2),
      transitions = [...clips.keys()].filter((j) => j && clips[j].overlap)
    return [
      '<div id="ruler"></div>',
      this.#lane('A', RULER, lane),
      this.#lane('B', RULER + lane + GAP, lane),
      ...transitions.map((j) => this.#transition(j, lane)),
      ...clips.map((clip, j) => this.#clip(clip, j, lane)),
      this.#app.band === 'tempo' ? this.#tempo.html(RULER, lane * 2 + GAP) : '',
      '<div id="ph"></div>',
    ].join('')
  }

  #lane(name: string, top: number, height: number): string {
    return `<div class="lane" style="top:${top}px;height:${height}px"><b>${name}</b></div>`
  }
  #transition(j: number, lane: number): string {
    const { mix, selected } = this.#app,
      from = mix.clips[j - 1].track.key,
      { track } = mix.clips[j],
      color = KEY_TONES[relate(from, track.key)],
      off = mix.offBy(j),
      offColor = off % 4 ? 'var(--no)' : off ? '#bbb' : 'var(--ok)',
      box = `top:${RULER}px;height:${lane * 2 + GAP}px`
    return (
      `<div class="ov ${j === selected ? 'sel' : ''}" data-j="${j}" style="${box}"><span class="tag" style="top:${lane + 3}px;color:var(--${color})">${escapeHtml(from || '?')}→${escapeHtml(track.key || '?')} <span style="color:${offColor}">${off ? `32 +${off}` : '32 ✓'}</span></span>${this.#times(j, lane)}</div>` +
      `<div class="sw" data-j="${j}" style="${box}"><i style="top:${lane + 4}px;padding:0 3px;left:-7px" title="Bass swap: drag">◆</i></div>` +
      this.#levels(j, lane)
    )
  }
  #levels(j: number, lane: number): string {
    const { mix, band } = this.#app
    if (band === 'tempo') return ''
    const { levels } = mix.clips[j]
    return LEVELS.map((name) => this.#level({ j, lane, name, band, level: levels[band][name] })).join('')
  }
  /** The handle of a line, on the track it belongs to */
  #level({ j, lane, name, band, level }: LevelHandle): string {
    const { label, color } = BAND_STYLES[band],
      onLaneB = (j % 2 === 1) === name.startsWith('in'),
      top = RULER + (onLaneB ? lane + GAP : 0) + HEADER + new VolumeScale(lane - HEADER).yOf(level)
    return `<div class="lv ${name} ${level === USUAL_LEVELS[band][name] ? '' : 'set'}" data-j="${j}" data-level="${name}" data-lane="${lane - HEADER}" style="--lv:${color};top:${top}px" title="${label}: ${LEVEL_TITLES[name]}. Drag up or down; double click resets"><span class="num">${Math.round(level * 100)}%</span></div>`
  }
  /** When the incoming track starts and the outgoing one is gone; the bass changes over at the ◆ between them */
  #times(j: number, lane: number): string {
    const { mix } = this.#app,
      [before, clip] = [mix.clips[j - 1], mix.clips[j]],
      tag = (side: 'in' | 'out', second: number, track: number): string =>
        `<span class="tm-${side} num" style="top:${lane + 3}px" title="In the track itself: ${clock(track)}">MIX ${side.toUpperCase()} <b>${clock(mix.toClock(second))}</b></span>`
    return tag('in', clip.start, clip.in) + tag('out', before.end, before.out)
  }
  #clip(clip: Clip, j: number, lane: number): string {
    const { selected } = this.#app,
      isSelected = j === selected || j === selected - 1,
      top = RULER + (j % 2 ? lane + GAP : 0),
      cutAway = clip.trimmed ? { start: clip.in, end: clip.track.len - clip.out } : { start: 0, end: 0 }
    return (
      `<div class="clip ${isSelected ? 'sel' : ''}" data-j="${j}" style="--c:var(--${j % 2 ? 'B' : 'A'});top:${top}px;height:${lane}px">` +
      this.#header(clip, j) +
      this.#buttons(j) +
      `<div class="tm l" title="Drag to cut the start">${this.#cutAway(cutAway.start)}</div>` +
      `<div class="tm r" title="Drag to cut the end">${this.#cutAway(cutAway.end)}</div>` +
      '<canvas></canvas></div>'
    )
  }
  #header({ track, start }: Clip, j: number): string {
    const { api, mix } = this.#app,
      bpm = mix.bpmAt(start),
      stretched = Math.abs(track.bpm - bpm) > 0.05,
      unsure = track.confidence !== undefined && track.confidence < UNSURE
    return (
      `<div class="hd"><img alt="" draggable="false" src="${escapeHtml(api.coverUrl(track))}"><b>${j + 1}. ${escapeHtml(track.title)}</b>${this.#key(track.key)}<span class="by">${escapeHtml(track.artist)}</span>` +
      `<span class="num">${track.bpm.toFixed(1)}${stretched ? ` → ${bpm.toFixed(1)}` : ''}</span>` +
      (unsure
        ? '<span class="weak" title="The analysis is not sure where the 32 starts here. Check by ear">32?</span>'
        : '') +
      '</div>'
    )
  }
  /** Beside the title; pressing it lists what goes with it */
  #key(key: string): string {
    const text = escapeHtml(key)
    return text && `<u class="key" data-key="${text}" title="Show what goes after ${text}">${text}</u>`
  }
  #buttons(j: number): string {
    const last = this.#app.mix.clips.length - 1
    return (
      '<div class="ctl"><span title="Move the 32 grid by one bar (Shift: one beat)">32</span>' +
      '<u data-n="-1" title="32 grid one bar earlier (Shift: one beat)">◀</u><u data-n="1" title="32 grid one bar later (Shift: one beat)">▶</u>' +
      (j ? '<u data-mv="-1" title="Play earlier in the mix">⇤</u>' : '') +
      (j < last ? '<u data-mv="1" title="Play later in the mix">⇥</u>' : '') +
      '<u data-alike title="Find tracks that sound alike">≈</u>' +
      '<u class="x" title="Remove">×</u></div>'
    )
  }
  /** How much of the track is left out at an edge */
  #cutAway(seconds: number): string {
    return seconds >= 1 ? `<span class="num">−${clock(seconds)}</span>` : ''
  }
}
