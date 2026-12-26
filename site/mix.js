// The two tracks at the top of the page: the lower one can be dragged, and both are heard with their bass swapped halfway
const BAR = (60 / 128) * 4
const STEP = 4
const COLORS = ['#2f6bff', '#ff9a1f', '#f4f4f4']
const SHARES = [0.92, 0.66, 0.4]
const SIGNS = { play: 'M4 2.2v11.6L13.5 8z', stop: 'M3 3h10v10H3z' }
const [canvas, lanes, range, button, sign, clock, told] = ['canvas', 'lanes', 'overlap', 'play', 'sign', 'clock', 'told'].map((id) => document.getElementById(id))
const pen = canvas.getContext('2d')
const tracks = [
  { file: 'a.mp3', title: 'Night Bus North', artist: 'Kestrel', bars: 32, color: '#5b94ff' },
  { file: 'b.mp3', title: 'Second Sunrise', artist: 'Kestrel', bars: 48, color: '#fe7930' },
]
let overlap = 16
let held = null
let head = 0
let playing = null
let context = null

const start = (j) => (j === 0 ? 0 : tracks[0].bars - (held?.overlap ?? overlap))
const total = () => start(1) + tracks[1].bars
// The widest it can get, so nothing changes its scale under the pointer
const scale = () => (canvas.clientWidth - 24) / (tracks[0].bars + tracks[1].bars)
const x = (bar) => 12 + bar * scale()

/** Volume of a track at a bar of the mix, 0..1 */
function volume(j, bar) {
  const [from, long] = [start(1), tracks[0].bars - start(1)]
  if (long <= 0) return 1
  const p = Math.min(1, Math.max(0, (bar - from) / long))
  return j === 0 ? Math.min(1, 2 - 2 * p) : Math.min(1, 0.15 + 1.7 * p)
}
const hasBass = (j, bar) => {
  const swap = (start(1) + tracks[0].bars) / 2
  return start(1) >= tracks[0].bars || (j === 0 ? bar < swap : bar >= swap)
}

function draw() {
  const [w, h, dense] = [canvas.clientWidth, canvas.clientHeight, devicePixelRatio || 1]
  if (canvas.width !== Math.round(w * dense)) canvas.width = Math.round(w * dense)
  canvas.height = Math.round(h * dense)
  pen.setTransform(dense, 0, 0, dense, 0, 0)
  const lane = h / 2
  tracks.forEach((track, j) => {
    const [left, right, top] = [x(start(j)), x(start(j) + track.bars), j * lane]
    pen.fillStyle = '#141414'
    pen.fillRect(left, top + 4, right - left, lane - 8)
    pen.fillStyle = track.color
    pen.fillRect(left, top + 4, 3, lane - 8)
    pen.font = '700 14px Archivo, sans-serif'
    pen.fillStyle = '#fff'
    pen.fillText(track.title, left + 12, top + 23)
    const middle = top + 30 + (lane - 38) / 2
    const half = (lane - 42) / 2
    if (track.waves) {
      for (let px = Math.ceil(left) + 3; px < right; px += 1) {
        const bar = (px - 12) / scale()
        const at = Math.floor(((bar - start(j)) / track.bars) * track.waves[0].length)
        track.waves.forEach((wave, k) => {
          const quiet = k === 0 && !hasBass(j, bar) ? 0.12 : 1
          const high = Math.max(0.5, (wave[at] || 0) ** 1.3 * SHARES[k] * half * volume(j, bar) * quiet)
          pen.fillStyle = COLORS[k]
          pen.fillRect(px, middle - high, 1, high * 2)
        })
      }
    }
    pen.fillStyle = '#ffffff70'
    for (let bar = 0; bar <= track.bars; bar += 8) pen.fillRect(Math.round(x(start(j) + bar)), top + 30, 1, lane - 38)
  })
  const swap = (start(1) + tracks[0].bars) / 2
  if (start(1) < tracks[0].bars) {
    pen.fillStyle = '#fff'
    pen.fillRect(Math.round(x(swap)) - 1, 30, 2, h - 38)
    pen.font = '600 13px Archivo, sans-serif'
    pen.fillText('Bass swap', x(swap) + 8, h - 12)
  }
  pen.fillStyle = '#ff3b30'
  pen.fillRect(x(head) - 1, 0, 2, h)
  const second = Math.floor(head * BAR)
  clock.value = `${Math.floor(second / 60)}:${String(second % 60).padStart(2, '0')}`
}

async function load() {
  context ??= new AudioContext()
  await context.resume()
  await Promise.all(
    tracks.map(async (track) => {
      track.sound ??= await context.decodeAudioData(await (await fetch(track.file)).arrayBuffer())
    }),
  )
}
function sound(from) {
  const at = context.currentTime + 0.06
  const nodes = tracks.map((track, j) => {
    const [source, bass, gain] = [context.createBufferSource(), context.createBiquadFilter(), context.createGain()]
    source.buffer = track.sound
    Object.assign(bass, { type: 'lowshelf' })
    bass.frequency.value = 180
    source.connect(bass).connect(gain).connect(context.destination)
    const inside = Math.max(0, from - start(j))
    if (inside < track.bars) source.start(at + Math.max(0, start(j) - from) * BAR, inside * BAR)
    const points = Array.from({ length: 200 }, (_, i) => from + (i / 199) * Math.max(0.1, total() - from))
    const seconds = Math.max(0.1, total() - from) * BAR
    gain.gain.setValueCurveAtTime(points.map((bar) => 0.7 * volume(j, bar)), at, seconds)
    bass.gain.setValueAtTime(hasBass(j, from) ? 0 : -26, at)
    const swap = (start(1) + tracks[0].bars) / 2
    if (swap > from) bass.gain.setTargetAtTime(j === 1 ? 0 : -26, at + (swap - from) * BAR, 0.02)
    return source
  })
  return { nodes, at, from }
}
function stop() {
  playing?.nodes.forEach((node) => {
    try { node.stop() } catch { /* it never began */ }
    node.disconnect()
  })
  playing = null
  show()
}
function show() {
  sign.setAttribute('d', SIGNS[playing ? 'stop' : 'play'])
  button.setAttribute('aria-label', playing ? 'Stop' : 'Play')
}
async function play(from) {
  stop()
  told.textContent = 'Loading…'
  try {
    await load()
  } catch {
    told.textContent = 'The sound could not be loaded. Check your connection and press play again.'
    return
  }
  playing = sound(from)
  tell()
  show()
  requestAnimationFrame(run)
}
function run() {
  if (!playing) return
  head = Math.max(playing.from, playing.from + (context.currentTime - playing.at) / BAR)
  if (head >= total()) {
    head = 0
    stop()
  }
  draw()
  if (playing) requestAnimationFrame(run)
}
function tell() {
  told.textContent = overlap ? `They overlap for ${overlap} bars. Drag the lower track to change it.` : 'One after the other. Drag the lower track to overlap them.'
}
function choose(bars) {
  overlap = Math.min(32, Math.max(0, bars))
  range.value = overlap / STEP
  tell()
  // Listened to again from a little before the transition
  head = Math.max(0, start(1) - 4)
  if (playing) play(head)
  draw()
}

button.addEventListener('click', () => {
  if (playing) return stop()
  if (head === 0) head = Math.max(0, start(1) - 4)
  play(head)
})
range.addEventListener('input', () => choose(range.value * STEP))
const place = (e) => {
  const box = canvas.getBoundingClientRect()
  return [(e.clientX - box.left - 12) / scale(), (e.clientY - box.top) / box.height]
}
const isOnLower = ([bar, y]) => y > 0.5 && bar >= start(1) && bar <= total()
canvas.addEventListener('pointerdown', (e) => {
  const at = place(e)
  held = { from: at[0], began: overlap, overlap, drags: isOnLower(at), moved: false }
  canvas.setPointerCapture(e.pointerId)
})
canvas.addEventListener('pointermove', (e) => {
  const at = place(e)
  if (!held) {
    canvas.style.cursor = isOnLower(at) ? 'grab' : 'pointer'
    return
  }
  if (held.drags && Math.abs(at[0] - held.from) * scale() > 4) held.moved = true
  if (held.moved) {
    canvas.style.cursor = 'grabbing'
    held.overlap = Math.min(32, Math.max(0, Math.round((held.began - at[0] + held.from) / STEP) * STEP))
    draw()
  }
})
canvas.addEventListener('pointerup', (e) => {
  if (!held) return
  const { moved, overlap: chosen, began } = held
  held = null
  if (moved) {
    if (chosen !== began) choose(chosen)
    draw()
    return
  }
  head = Math.min(total() - 1, Math.max(0, place(e)[0]))
  if (playing) play(head)
  draw()
})
canvas.addEventListener('pointercancel', () => {
  held = null
  draw()
})

// The newest version beside the button; without an answer nothing is shown
fetch('https://api.github.com/repos/tomas-sereikis/mix-planner/releases/latest')
  .then((reply) => reply.json())
  .then(({ tag_name: tag }) => {
    const version = document.getElementById('version')
    if (tag) Object.assign(version, { textContent: `Version ${tag.slice(1)}.`, hidden: false })
  })
  .catch(() => {})
new ResizeObserver(draw).observe(canvas)
document.fonts.ready.then(draw)
const waves = await (await fetch('waves.json')).json()
tracks.forEach((track, j) => {
  track.waves = waves['ab'[j]].map((wave) => Array.from(wave, (c) => (c.charCodeAt(0) - 35) / 60))
})
head = start(1) - 4
draw()
