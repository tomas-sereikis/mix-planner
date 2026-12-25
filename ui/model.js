// The mix, without any screen or sound: positions, 32-beat phrases, snapping and EQ.
// A clip plays track seconds [inP, outP] stretched to the master tempo; ov = bars it shares with the clip before it.

export const splitKey = k => [parseInt(k), k.slice(-1)];
// 0 same key, 1 neighbour (±1 or the other mode), 2 energy boost (+2), 9 clash
export function rel(a, b) {
  if (!a || !b) return 9;
  const [an, am] = splitKey(a),
    [bn, bm] = splitKey(b),
    d = (bn - an + 12) % 12;
  if (am !== bm) return an === bn ? 1 : 9;
  return d === 0 ? 0 : d === 1 || d === 11 ? 1 : d === 2 ? 2 : 9;
}

const EPS = 0.02;
export const near = (a, x) => a.reduce((b, v) => (Math.abs(v - x) < Math.abs(b - x) ? v : b), a[0]);
const beat = t => 60 / t.bpm;
export const barT = t => 4 * beat(t);

// 32 lines of a track. Until it is analysed they are counted from Traktor's grid.
export function phrases(t) {
  if (t.phrases?.length > 1) return t.phrases;
  const g = t.grid || 0,
    n = Math.max(1, Math.floor((t.len - g) / (32 * beat(t))));
  return Array.from({ length: n + 1 }, (_, i) => g + i * 32 * beat(t));
}
// Every `step` beats, counted from the 32 lines. Dragging snaps to 4
export function marks(t, step = 4) {
  const P = phrases(t),
    d = step * beat(t),
    o = [];
  for (let x = P[0] - d; x >= -EPS; x -= d) o.unshift(Math.max(0, x));
  P.forEach((l, i) => {
    const e = P[i + 1] ?? t.len + EPS;
    o.push(l); // also when it falls on the very end of the file
    for (let x = l + d; x < e - 0.05; x += d) o.push(x);
  });
  return o;
}
export function ends(t) {
  const p = phrases(t);
  return { inP: Math.max(0, p[0]), outP: Math.min(t.len, p[p.length - 1]) };
}
// Where second x of a track sits: phrase number n and beat b (0..31) in it
export function pos32(t, x) {
  const p = phrases(t);
  let i = -1;
  while (i + 1 < p.length && p[i + 1] <= x + EPS) i++;
  const b = Math.floor((x - (i < 0 ? p[0] : p[i])) / beat(t) + 0.05);
  return { n: i + 1, b: ((b % 32) + 32) % 32 };
}

export const MODES = {
  // p: position in the overlap 0..1, s: swap point. Bands are [low, mid, high]; A leaves, B comes in
  Bass: (p, s) => ({
    A: [p < s ? 1 : 0, p < 0.85 ? 1 : 1 - ((p - 0.85) / 0.15) * 0.7, p < 0.7 ? 1 : 1 - (p - 0.7) / 0.3],
    B: [p < s ? 0 : 1, Math.min(1, 0.3 + (p / 0.4) * 0.7), Math.min(1, 0.2 + (p / 0.3) * 0.8)],
    vA: p < 0.9 ? 1 : 1 - (p - 0.9) / 0.1,
    vB: Math.min(1, 0.6 + (p / 0.25) * 0.4),
  }),
  Blend: (p, s) => {
    const x = Math.max(0, Math.min(1, (p - s) / 0.25 + 0.5));
    return {
      A: [1 - x, 1 - x * 0.5, 1 - x * 0.6],
      B: [x, 0.5 + x * 0.5, 0.4 + x * 0.6],
      vA: Math.min(1, 2 - 2 * p),
      vB: Math.min(1, p * 2),
    };
  },
  Cut: (p, s) => ({ A: [1, 1, 1], B: [1, 1, 1], vA: p < s ? 1 : 0, vB: p < s ? 0 : 1 }),
};

export class Mix {
  clips = [];
  tempo = null; // null: the first track's

  get bpm() {
    return this.tempo || this.clips[0]?.t.bpm || 128;
  }
  get bar() {
    return 240 / this.bpm;
  }
  get total() {
    return this.clips.at(-1)?.e ?? 0;
  }
  // Playback rate: track seconds per mix second. A slower track runs faster to reach the master tempo.
  rate(t) {
    return this.bpm / t.bpm;
  }

  // Never more than two tracks at once: a track starts after the one before the last has ended
  layout() {
    this.clips.forEach((m, i) => {
      const d = (m.outP - m.inP) / this.rate(m.t),
        p = this.clips[i - 1];
      if (p) {
        m.ov = Math.max(0, Math.min(m.ov, Math.floor(Math.min(d, p.e - Math.max(p.s, this.clips[i - 2]?.e ?? 0)) / this.bar + 1e-6)));
        m.s = p.e - m.ov * this.bar;
      } else m.s = 0;
      m.e = m.s + d;
    });
    return this;
  }
  add(t, at = this.clips.length) {
    const m = { t, ...ends(t), ov: 32, mode: 'Bass', swap: 0.5, trimmed: false };
    this.clips.splice(at, 0, m);
    this.layout();
    return m;
  }
  remove(j) {
    this.clips.splice(j, 1);
    this.layout();
  }
  move(j, by) {
    const k = j + by;
    if (k < 0 || k >= this.clips.length) return j;
    this.clips.splice(k, 0, this.clips.splice(j, 1)[0]);
    this.layout();
    return k;
  }
  // A track's analysis arrived or its grid was moved: clips that were not trimmed by hand follow it
  regrid(t) {
    this.clips.filter(m => m.t === t && !m.trimmed).forEach(m => Object.assign(m, ends(t)));
    this.layout();
  }
  len(m) {
    return m.ov * this.bar;
  }

  // Swap line at x seconds into the overlap, on B's nearest 4 beats (`big`: on its 32)
  setSwap(j, x, big) {
    const m = this.clips[j],
      len = this.len(m);
    if (!len) {
      m.swap = 0.5;
      return;
    }
    const inside = step =>
      marks(m.t, step)
        .map(l => (l - m.inP) / this.rate(m.t))
        .filter(v => v >= -0.01 && v <= len + 0.01);
    let c = inside(big ? 32 : 4);
    if (!c.length) c = inside(4);
    m.swap = c.length ? Math.max(0, Math.min(1, near(c, x) / len)) : 0.5;
  }
  setOverlap(j, bars) {
    const m = this.clips[j];
    m.ov = bars;
    this.layout();
    this.setSwap(j, this.len(m) / 2);
  }
  // Move clip j so it starts at mix second `want`, on a bar of the clip before it (`big`: their 32s together)
  slide(j, want, big) {
    const m = this.clips[j],
      p = this.clips[j - 1],
      swap = m.swap * this.len(m);
    let s = want;
    const from = Math.max(p.s, this.clips[j - 2]?.e ?? 0);
    {
      const step = big ? 32 : 4,
        own = marks(m.t, step).find(l => l >= m.inP - EPS) ?? m.inP,
        q = (own - m.inP) / this.rate(m.t);
      const c = marks(p.t, step)
        .map(l => p.s + (l - p.inP) / this.rate(p.t) - q)
        .filter(v => v >= from - 0.01 && v <= p.e + 0.01);
      if (c.length) s = near(c, want);
    }
    m.ov = Math.max(0, Math.round((p.e - s) / this.bar));
    this.layout();
    this.setSwap(j, Math.min(swap, this.len(m)));
  }
  trim(j, left, x, big) {
    const m = this.clips[j],
      n = this.clips[j + 1],
      min = 8 * barT(m.t),
      s0 = m.swap * this.len(m),
      s1 = n ? n.swap * this.len(n) : 0;
    const v = near(marks(m.t, big ? 32 : 4), x);
    if (left) m.inP = Math.max(0, Math.min(m.outP - min, v));
    else {
      m.outP = Math.max(m.inP + min, v);
      while (m.outP > m.t.len + EPS) m.outP -= barT(m.t);
    }
    m.trimmed = true;
    this.layout();
    if (j) this.setSwap(j, s0);
    if (n) this.setSwap(j + 1, s1);
  }
  // Cut the track that plays at mix second x so that it starts (`left`) or ends there. In a transition the start is
  // the incoming track's, the end the outgoing one's. Returns the clip's index, or -1 when too little would be left.
  cut(left, x) {
    const on = this.clips.map((_, i) => i).filter(i => this.clips[i].s <= x + EPS && this.clips[i].e > x + EPS),
      j = (left ? on.at(-1) : on[0]) ?? -1,
      m = this.clips[j];
    if (!m) return -1;
    const at = near(marks(m.t, 4), m.inP + (x - m.s) * this.rate(m.t));
    if ((left ? m.outP - at : at - m.inP) < 8 * barT(m.t) - EPS) return -1;
    const before = this.around(j);
    this.trim(j, left, at);
    this.settle(j, before);
    return j;
  }
  // The transitions into and out of clip j, to be put right by settle() after its ends were cut
  around(j) {
    return [j, j + 1].map(k => {
      const c = k ? this.clips[k] : null;
      return { ov: c?.ov ?? 0, swap: c?.swap, on32: !!c?.ov && !this.off32(k) };
    });
  }
  // Both transitions keep their length if the track is still long enough for them, otherwise they share it.
  // A cut may fall between two 32 lines: the overlap then changes a little, so the tracks stay on the 32.
  settle(j, [a, b]) {
    const m = this.clips[j],
      bars = Math.floor((m.outP - m.inP) / barT(m.t) + 1e-6),
      first = Math.min(a.ov, Math.max(Math.floor(bars / 2), bars - b.ov));
    if (a.ov) m.ov = first;
    if (b.ov) this.clips[j + 1].ov = Math.min(b.ov, bars - first);
    this.layout();
    if (a.ov) this.align(j, a);
    if (b.ov) this.align(j + 1, b);
  }
  // The nearest length that puts the 32s together where the bass is swapped
  align(j, { swap, on32 }) {
    const m = this.clips[j],
      ov = m.ov;
    const fits = bars => {
      m.ov = bars;
      this.layout();
      this.setSwap(j, swap * this.len(m));
      return m.ov === bars && !this.off32(j);
    };
    if (fits(ov) || !on32) return;
    for (let d = 1; d <= 16; d++) for (const v of [ov + d, ov - d]) if (v >= Math.min(ov, 4) && fits(v)) return;
    fits(ov);
  }
  // Beats by which clip j's 32 lines miss those of the clip before it, measured at the swap line. 0 = on the 32
  off32(j) {
    const m = this.clips[j],
      p = this.clips[j - 1],
      x = m.s + m.swap * this.len(m);
    const l = near(phrases(m.t), m.inP + (x - m.s) * this.rate(m.t)),
      y = m.s + (l - m.inP) / this.rate(m.t);
    return pos32(p.t, p.inP + (y - p.s) * this.rate(p.t)).b;
  }
  // [low, mid, high, volume] of clip j at mix second x
  gains(j, x) {
    const m = this.clips[j],
      n = this.clips[j + 1];
    if (x < m.s || x > m.e) return [0, 0, 0, 0];
    let g = [1, 1, 1, 1];
    if (j && m.ov && x < m.s + this.len(m)) {
      const r = MODES[m.mode]((x - m.s) / this.len(m), m.swap);
      g = [...r.B, r.vB];
    }
    if (n?.ov && x > n.s) {
      const r = MODES[n.mode](Math.min(1, (x - n.s) / this.len(n)), n.swap);
      g = g.map((v, i) => v * (i < 3 ? r.A[i] : r.vA));
    }
    return g;
  }
  toJSON() {
    return {
      tempo: this.tempo,
      clips: this.clips.map(m => ({
        file: m.t.file,
        title: m.t.title,
        artist: m.t.artist,
        inP: m.inP,
        outP: m.outP,
        ov: m.ov,
        mode: m.mode,
        swap: m.swap,
        trimmed: m.trimmed,
      })),
    };
  }
  // Clips whose file is gone are left out and returned
  static load(doc, find) {
    const mix = new Mix(),
      missing = [];
    mix.tempo = doc.tempo ?? null;
    for (const c of doc.clips) {
      const t = find(c.file);
      if (!t?.bpm) {
        missing.push(c);
        continue;
      }
      const m = { t, inP: c.inP, outP: c.outP, ov: c.ov, mode: MODES[c.mode] ? c.mode : 'Bass', swap: c.swap, trimmed: !!c.trimmed };
      if (!m.trimmed) Object.assign(m, ends(t));
      mix.clips.push(m);
    }
    mix.layout();
    return { mix, missing };
  }
}

// Move a track's 32 grid by some beats
export function shiftGrid(t, beats) {
  const d = beats * beat(t),
    P = phrases(t).map(x => x + d),
    long = 32 * beat(t);
  while (P[0] - long >= -EPS) P.unshift(P[0] - long);
  while (P.at(-1) + long <= t.len + EPS) P.push(P.at(-1) + long);
  t.phrases = P.filter(x => x >= -EPS && x <= t.len + EPS).map(x => Math.max(0, x));
  t.grid = t.phrases[0] % barT(t);
  t.confidence = 1;
}
