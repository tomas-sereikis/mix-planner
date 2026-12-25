// Sound: both tracks of a transition at the master tempo, EQ drawn as automation curves ahead of time,
// so it stays right when the window is hidden. Only tracks near the playhead are held in memory.
// The backend sends each track already at the master tempo with its key kept, so here everything plays at speed 1.
import { bytes } from './api.js';

const AHEAD = 45,
  STEP = 0.02;
export const dB = v => (v >= 0.99 ? 0 : Math.max(-40, 40 * (v - 1)));

export function chain(ctx, buffer, out) {
  const src = ctx.createBufferSource();
  src.buffer = buffer;
  const f = (type, hz) => {
    const b = ctx.createBiquadFilter();
    b.type = type;
    b.frequency.value = hz;
    return b;
  };
  const lo = f('lowshelf', 180),
    mi = f('peaking', 1000),
    hi = f('highshelf', 3000),
    g = ctx.createGain();
  mi.Q.value = 0.7;
  g.gain.value = 0;
  src.connect(lo).connect(mi).connect(hi).connect(g).connect(out);
  return { src, params: [lo.gain, mi.gain, hi.gain, g.gain], out: g };
}
// Gains of clip j from mix second `from` to its end, starting at context time `at`
export function automate(mix, j, c, at, from) {
  const m = mix.clips[j],
    dur = m.e - from;
  if (dur < STEP * 2) return;
  const n = Math.ceil(dur / STEP) + 1,
    curves = [0, 1, 2, 3].map(() => new Float32Array(n));
  for (let i = 0; i < n; i++) {
    const g = mix.gains(j, Math.min(m.e, from + (i / (n - 1)) * dur));
    for (let k = 0; k < 3; k++) curves[k][i] = dB(g[k]);
    curves[3][i] = g[3];
  }
  curves[3][n - 1] = 0;
  c.params.forEach((p, k) => p.setValueCurveAtTime(curves[k], at, dur));
}
export function start(ctx, mix, j, { buffer, out, at, from }) {
  const m = mix.clips[j],
    c = chain(ctx, buffer, out);
  c.src.start(at, m.inP / mix.rate(m.t) + from - m.s, m.e - from);
  automate(mix, j, c, at, from);
  return c;
}
export function master(ctx) {
  const l = ctx.createDynamicsCompressor();
  Object.entries({ threshold: -2, knee: 0, ratio: 20, attack: 0.002, release: 0.1 }).forEach(([k, v]) => (l[k].value = v));
  l.connect(ctx.destination);
  return l;
}

// The same track at another tempo is another sound
const key = (mix, t) => t.file + '@' + mix.rate(t);

export class Player {
  ctx = null;
  run = null;
  loading = false;
  #id = 0;
  #bufs = new Map();
  #timer = 0;
  constructor({ onState, onError }) {
    this.onState = onState;
    this.onError = onError;
  }

  get playing() {
    return !!this.run;
  }
  get active() {
    return this.playing || this.loading;
  }
  get pos() {
    return this.run ? Math.max(this.run.from, this.run.from + this.ctx.currentTime - this.run.t0) : null;
  }
  get held() {
    return this.#bufs.size;
  }

  buffer(mix, t) {
    const k = key(mix, t);
    if (!this.#bufs.has(k)) {
      const p = bytes('/audio', { f: t.file, rate: mix.rate(t) }).then(b => this.ctx.decodeAudioData(b));
      p.catch(() => this.#bufs.delete(k));
      this.#bufs.set(k, p);
    }
    return this.#bufs.get(k);
  }
  #open() {
    if (this.ctx) return;
    this.ctx = new AudioContext({ latencyHint: 'playback' });
    this.out = master(this.ctx);
  }
  async wake() {
    this.#open();
    await this.ctx.resume();
  }
  // Keeping the key takes seconds a track, so what is likely to be played next is made ready beforehand
  warm(mix, tracks) {
    if (this.active) return;
    this.#open();
    this.#keep(new Set(tracks.map(t => key(mix, t))));
    tracks.forEach(t => this.buffer(mix, t).catch(() => {})); // reported when it is really played
  }
  #keep(wanted) {
    for (const k of this.#bufs.keys()) if (!wanted.has(k)) this.#bufs.delete(k);
  }
  async play(mix, from) {
    this.stop();
    const id = ++this.#id;
    this.loading = true;
    this.onState();
    try {
      await this.wake();
      const now = mix.clips.map((m, j) => j).filter(j => mix.clips[j].s <= from + 0.5 && mix.clips[j].e > from);
      const bufs = await Promise.all(now.map(j => this.buffer(mix, mix.clips[j].t)));
      if (id !== this.#id) return;
      this.loading = false;
      this.run = { mix, from, t0: this.ctx.currentTime + 0.08, ch: new Map(), wait: new Set() };
      now.forEach((j, i) => this.#launch(j, bufs[i]));
      this.#timer = setInterval(() => this.#ahead(id), 500);
      this.#ahead(id);
    } catch (e) {
      if (id === this.#id) {
        this.stop();
        this.onError(e);
      }
    }
    this.onState();
  }
  #launch(j, buffer) {
    const r = this.run,
      m = r.mix.clips[j];
    // A track that loaded late joins at the right place instead of late
    const from = Math.max(m.s, r.from, r.from + this.ctx.currentTime + 0.05 - r.t0);
    if (from < m.e - 0.05) r.ch.set(j, start(this.ctx, r.mix, j, { buffer, out: this.out, at: r.t0 + from - r.from, from }));
  }
  #ahead(id) {
    const r = this.run,
      x = this.pos;
    if (!r || id !== this.#id) return;
    if (x >= r.mix.total) {
      this.stop();
      return;
    }
    const wanted = new Set();
    r.mix.clips.forEach((m, j) => {
      if (m.e < x || m.s > x + AHEAD) return;
      wanted.add(key(r.mix, m.t));
      if (r.ch.has(j) || r.wait.has(j)) return;
      r.wait.add(j);
      this.buffer(r.mix, m.t)
        .then(b => {
          if (this.run === r) this.#launch(j, b);
        })
        .catch(e => {
          if (this.run === r) this.onError(e);
        });
    });
    this.#keep(wanted);
  }
  // EQ or swap changed while playing: redraw the curves without interrupting the sound
  recurve() {
    if (!this.run) return;
    const { mix, ch, t0, from } = this.run,
      at = this.ctx.currentTime + 0.03;
    for (const [j, c] of ch) {
      const m = mix.clips[j],
        x = from + at - t0;
      if (x >= m.e) continue;
      const f = Math.max(x, m.s),
        when = Math.max(at, t0 + m.s - from);
      c.params.forEach(p => p.cancelScheduledValues(0));
      automate(mix, j, c, when, f);
    }
  }
  stop() {
    this.#id++;
    clearInterval(this.#timer);
    const was = this.active;
    if (this.run)
      for (const c of this.run.ch.values()) {
        try {
          c.src.stop();
        } catch {
          /* not started yet */
        }
        c.out.disconnect();
      }
    this.run = null;
    this.loading = false;
    if (was) this.onState();
  }
}

// Quick listen to one library track, outside the mix
export class Audition {
  track = null;
  loading = false;
  #src = null;
  #buf = null;
  #id = 0;
  #t0 = 0;
  #from = 0;
  constructor(player, { onState, onError }) {
    this.player = player;
    this.onState = onState;
    this.onError = onError;
  }
  get playing() {
    return !!this.#src;
  }
  get pos() {
    return this.#src ? Math.max(0, this.#from + this.player.ctx.currentTime - this.#t0) : 0;
  }
  get len() {
    return this.#buf?.duration || this.track?.len || 0;
  }
  // Without a position it starts a third in, where a club track is usually past its intro
  async play(t, share = 0.33) {
    const again = this.track === t && this.#buf;
    this.#silence();
    const id = ++this.#id,
      p = this.player;
    this.track = t;
    this.loading = !again;
    if (!again) this.#buf = null;
    this.onState();
    try {
      p.stop();
      await p.wake();
      const b = again ? this.#buf : await p.ctx.decodeAudioData(await bytes('/audio', { f: t.file }));
      if (id !== this.#id) return;
      this.#buf = b;
      this.loading = false;
      const src = p.ctx.createBufferSource();
      src.buffer = b;
      src.connect(p.out);
      this.#from = share * b.duration;
      this.#t0 = p.ctx.currentTime + 0.02;
      src.start(this.#t0, this.#from);
      src.onended = () => {
        if (this.#src === src) this.stop();
      };
      this.#src = src;
    } catch (e) {
      if (id === this.#id) {
        this.stop();
        this.onError(e);
      }
      return;
    }
    this.onState();
  }
  #silence() {
    const s = this.#src;
    this.#src = null;
    if (s) {
      s.stop();
      s.disconnect();
    }
  }
  stop() {
    if (!this.track) return;
    this.#id++;
    this.#silence();
    this.track = null;
    this.#buf = null;
    this.loading = false;
    this.onState();
  }
}
