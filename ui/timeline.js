// The mix on two lanes. Everything is redrawn from the model; only the visible part of a waveform is painted, so any zoom stays sharp.
import { $, esc, fmt, store } from './dom.js';
import { coverUrl } from './api.js';
import { MODES, marks, phrases, pos32, rel } from './model.js';

const LEFT = 16,
  RULER = 24,
  GAP = 20,
  MIN = 0.3, // px a second
  MAX = 300,
  FONT = 'Helvetica Neue,sans-serif';
// How much of the track is left out at an edge
const cutTag = s => (s >= 1 ? `<span class="num">−${fmt(s)}</span>` : '');
const listen = (move, up) => {
  const end = e => {
    removeEventListener('mousemove', move);
    removeEventListener('mouseup', end);
    up?.(e);
  };
  addEventListener('mousemove', move);
  addEventListener('mouseup', end);
};

export class Timeline {
  px = 4;
  auto = 0;
  lastClick = -1e9;
  drop = null;
  shift = 0; // px the picture is held back by while a start is being cut
  #raf = 0;
  constructor(app) {
    this.app = app;
    this.el = $('tl');
    this.in = $('tlIn');
    this.el.addEventListener('scroll', () => {
      if (app.player.playing && app.follow && Math.abs(this.el.scrollLeft - this.auto) > 2) app.setFollow(false);
      if (!this.#raf)
        this.#raf = requestAnimationFrame(() => {
          this.#raf = 0;
          this.repaint();
        });
    });
    this.#gestures();
    this.in.addEventListener('mousedown', e => this.#down(e));
    $('zi').onclick = () => this.zoom(1.8);
    $('zo').onclick = () => this.zoom(1 / 1.8);
    $('zf').onclick = () => this.fit();
    $('split').onmousedown = e => {
      e.preventDefault();
      const h = this.el.offsetHeight,
        y = e.clientY;
      listen(v => this.height(h + v.clientY - y));
    };
    addEventListener('resize', () => this.height(this.el.offsetHeight, true));
  }
  X(s) {
    return LEFT + s * this.px;
  }
  at(clientX) {
    return (clientX - this.in.getBoundingClientRect().left - LEFT) / this.px;
  }
  scroll(x) {
    this.el.scrollLeft = x;
    this.auto = this.el.scrollLeft;
  }
  height(h, keep) {
    h = Math.max(150, Math.min(innerHeight - 220, h));
    document.body.style.setProperty('--th', h + 'px');
    if (!keep) store.set('th', h);
    this.draw();
  }
  zoom(by, cx) {
    this.#zoomTo(this.px * by, this.#anchor(cx));
  }
  // The moment that stays in place while zooming: the playhead when it is followed, else what is under the pointer
  #anchor(cx = this.el.clientWidth / 2) {
    const { app } = this,
      ph = this.X(app.head) - this.el.scrollLeft;
    if (app.follow && app.player.playing && ph >= 0 && ph <= this.el.clientWidth) return { head: true, cx: ph };
    return { t: (this.el.scrollLeft + cx - LEFT) / this.px, cx };
  }
  #zoomTo(px, { t, cx, head }) {
    this.px = Math.max(MIN, Math.min(MAX, px));
    this.place();
    this.scroll(this.X(head ? this.app.head : t) - cx);
    this.repaint();
    this.playhead();
  }
  // Pinching arrives as gesture events in the app's engine and as Ctrl + wheel in others; drawn once a frame
  #gestures() {
    let from = null,
      next = null,
      raf = 0;
    const left = () => this.el.getBoundingClientRect().left,
      frame = f => {
        next = f;
        if (!raf)
          raf = requestAnimationFrame(() => {
            raf = 0;
            next();
          });
      };
    const pinch = e => {
      e.preventDefault();
      if (!from) return;
      const { px, at } = from,
        { scale } = e;
      frame(() => this.#zoomTo(px * Math.pow(scale, 1.5), at));
    };
    // Anywhere else in the window a pinch does nothing, instead of enlarging the page
    addEventListener('gesturestart', e => {
      e.preventDefault();
      from = this.el.contains(e.target) ? { px: this.px, at: this.#anchor(e.clientX - left()) } : null;
    });
    addEventListener('gesturechange', pinch);
    addEventListener('gestureend', e => {
      pinch(e);
      from = null;
    });
    // One anchor for a whole run of wheel steps: taken anew at each, rounding would let the picture creep away
    let run = null;
    addEventListener(
      'wheel',
      e => {
        if (!e.ctrlKey && !e.metaKey) {
          // Two fingers rarely move straight apart: no sliding during a pinch
          if (from) e.preventDefault();
          return;
        }
        e.preventDefault();
        if (from || !this.el.contains(e.target)) return;
        const x = e.clientX;
        if (!run || e.timeStamp - run.time > 250 || Math.abs(x - run.x) > 3) run = { x, px: this.px, at: this.#anchor(x - left()) };
        run.time = e.timeStamp;
        run.px = Math.max(MIN, Math.min(MAX, run.px * Math.exp(-e.deltaY * 0.01)));
        const { px, at } = run;
        frame(() => this.#zoomTo(px, at));
      },
      { passive: false },
    );
  }
  fit() {
    this.px = Math.max(0.3, Math.min(12, (this.el.clientWidth - 60) / Math.max(60, this.app.mix.total)));
    this.draw();
    this.scroll(0);
  }
  show(s) {
    const x = this.X(s) - this.el.scrollLeft;
    if (x < 40 || x > this.el.clientWidth * 0.7) this.scroll(this.X(s) - 200);
  }

  playhead(follow) {
    const { app } = this,
      ph = $('ph'),
      x = this.X(app.head);
    if (ph) ph.style.left = x + 'px';
    this.clock();
    if (follow && app.follow && app.player.playing) {
      const v = x - this.el.scrollLeft;
      if (v > this.el.clientWidth - 80 || v < 0) this.scroll(x - 80);
    }
  }
  clock() {
    const { mix, head } = this.app;
    $('time').textContent = fmt(head) + '.' + Math.floor((head * 10) % 10);
    $('pos').innerHTML = mix.clips
      .map((m, j) => [m, j])
      .filter(([m]) => head >= m.s - 0.001 && head < m.e)
      .slice(-2)
      .sort((a, b) => (a[1] % 2) - (b[1] % 2))
      .map(([m, j]) => {
        const q = pos32(m.t, m.inP + (head - m.s) * mix.rate(m.t)),
          L = j % 2 ? 'B' : 'A';
        return `<span class="pp num" style="--c:var(--${L})" title="32 number ${q.n}, beat ${q.b + 1}"><b>${L}</b><span class="tr"><i style="width:${((q.b + 1) / 32) * 100}%"></i></span><span class="n">${q.n} · ${q.b + 1}</span></span>`;
      })
      .join('');
  }

  draw() {
    const { app } = this,
      { mix, sel } = app,
      C = mix.clips,
      tot = mix.total;
    const lh = (this.lh = Math.max(40, (this.el.clientHeight - RULER - GAP - 12) / 2)),
      full = lh * 2 + GAP;
    if (!C.length) {
      this.in.innerHTML = `<div id="blank" style="width:${this.el.clientWidth}px">Drag a track here from the list below, or select it and press Enter.<br>After the first track the list shows what fits next.</div><div id="ph" hidden></div>`;
    } else {
      let h = `<div id="ruler"></div><div class="lane" style="top:${RULER}px;height:${lh}px"><b>A</b></div><div class="lane" style="top:${RULER + lh + GAP}px;height:${lh}px"><b>B</b></div>`;
      C.forEach((m, j) => {
        if (!j || !m.ov) return;
        const r = rel(C[j - 1].t.key, m.t.key),
          off = mix.off32(j);
        h +=
          `<div class="ov ${j === sel ? 'sel' : ''}" data-j="${j}" style="top:${RULER}px;height:${full}px"><span class="tag" style="top:${lh + 3}px;color:var(--${r < 2 ? 'ok' : r === 2 ? 'en' : 'no'})">${esc(C[j - 1].t.key || '?')}→${esc(m.t.key || '?')} <span style="color:${off % 4 ? 'var(--no)' : off ? '#bbb' : 'var(--ok)'}">${off ? '32 +' + off : '32 ✓'}</span></span></div>` +
          `<div class="sw" data-j="${j}" style="top:${RULER}px;height:${full}px"><i style="top:${lh + 4}px;padding:0 3px;left:-7px" title="${m.mode} swap: drag">◆</i></div>`;
      });
      C.forEach((m, j) => {
        const t = m.t,
          weak = t.confidence < 0.25;
        h +=
          `<div class="clip ${j === sel || j === sel - 1 ? 'sel' : ''}" data-j="${j}" style="--c:var(--${j % 2 ? 'B' : 'A'});top:${RULER + (j % 2 ? lh + GAP : 0)}px;height:${lh}px"><div class="hd"><img alt="" draggable="false" src="${esc(coverUrl(t))}"><b>${j + 1}. ${esc(t.title)}</b><span class="by">${esc(t.artist)}</span><span class="num">${t.bpm.toFixed(1)}${Math.abs(t.bpm - mix.bpm) > 0.05 ? ' → ' + mix.bpm.toFixed(1) : ''}</span><span>${esc(t.key)}</span>` +
          (weak ? '<span class="weak" title="The analysis is not sure where the 32 starts here. Check by ear">32?</span>' : '') +
          '</div><div class="ctl"><span title="Move the 32 grid by one bar (Shift: one beat)">32</span><u data-n="-1" title="32 grid one bar earlier (Shift: one beat)">◀</u><u data-n="1" title="32 grid one bar later (Shift: one beat)">▶</u>' +
          (j ? '<u data-mv="-1" title="Play earlier in the mix">⇤</u>' : '') +
          (j < C.length - 1 ? '<u data-mv="1" title="Play later in the mix">⇥</u>' : '') +
          `<u class="x" title="Remove">×</u></div><div class="tm l" title="Drag to cut the start">${m.trimmed ? cutTag(m.inP) : ''}</div><div class="tm r" title="Drag to cut the end">${m.trimmed ? cutTag(t.len - m.outP) : ''}</div><canvas></canvas></div>`;
      });
      if (this.drop != null) h += `<div class="drop" style="left:${this.drop.x}px"></div>`;
      this.in.innerHTML = h + '<div id="ph"></div>';
      this.in.querySelectorAll('.clip .hd img').forEach(i => (i.onerror = () => i.remove()));
    }
    this.place();
    this.repaint();
    this.#transition();
    $('mixinfo').textContent = C.length ? `${C.length} track${C.length > 1 ? 's' : ''} · ${fmt(tot)}` : '';
    if (document.activeElement !== $('mbpm')) $('mbpm').value = C.length || mix.tempo ? mix.bpm.toFixed(1) : '';
    this.playhead();
  }
  // Everything that depends on the zoom. Elements stay, so zooming neither flickers nor loses the gesture
  place() {
    const { mix } = this.app,
      C = mix.clips,
      put = (el, s, len) => {
        el.style.left = this.X(s) + 'px';
        if (len != null) el.style.width = len * this.px + 'px';
      };
    this.in.style.width = Math.max(this.el.clientWidth, this.X(mix.total) + 200) + 'px';
    if (!C.length) return;
    const step = [1, 2, 5, 10, 15, 30, 60, 120, 300].find(s => s * this.px >= 70) || 600;
    let h = '';
    for (let s = 0; s <= mix.total + step; s += step) h += `<span style="left:${this.X(s)}px">${fmt(s)}</span>`;
    $('ruler').innerHTML = h;
    const each = (q, f) => this.in.querySelectorAll(q).forEach(el => f(el, C[el.dataset.j]));
    each('.clip', (el, m) => put(el, m.s, m.e - m.s));
    each('.ov', (el, m) => put(el, m.s, mix.len(m)));
    each('.sw', (el, m) => put(el, m.s + m.swap * mix.len(m)));
  }
  repaint() {
    this.in.querySelectorAll('.clip').forEach(el => this.#paint(el, +el.dataset.j));
  }

  #paint(el, j) {
    const { mix, waves } = this.app,
      m = mix.clips[j],
      cv = el.querySelector('canvas'),
      L = this.X(m.s),
      PX = this.px;
    const v0 = Math.max(0, this.el.scrollLeft - this.shift - L),
      v1 = Math.min((m.e - m.s) * PX, this.el.scrollLeft - this.shift + this.el.clientWidth - L);
    el.querySelector('.hd').style.left = Math.max(0, v0) + 'px';
    el.querySelector('.ctl').style.right = Math.max(0, (m.e - m.s) * PX - v1) + 'px';
    if (v1 <= v0) {
      cv.width = 0;
      return;
    }
    cv.style.left = v0 + 'px';
    cv.style.width = v1 - v0 + 'px';
    const c = cv.getContext('2d'),
      dpr = devicePixelRatio,
      W = (cv.width = Math.ceil((v1 - v0) * dpr)),
      H = (cv.height = Math.round(cv.clientHeight * dpr)),
      f = mix.rate(m.t),
      mid = H / 2 + 4 * dpr;
    const sec = x => m.inP + ((v0 + x / dpr) / PX) * f,
      px = t => (((t - m.inP) / f) * PX - v0) * dpr;
    const P = phrases(m.t),
      bt = 60 / m.t.bpm,
      w = waves.get(m.t.file);
    P.forEach((l, i) => {
      if (i % 2) {
        const a = px(l);
        c.fillStyle = 'rgba(255,255,255,.055)';
        c.fillRect(a, 0, px(P[i + 1] ?? l + 32 * bt) - a, H);
      }
    });
    if (!w) {
      c.fillStyle = '#777';
      c.font = `${11 * dpr}px ${FONT}`;
      c.fillText(m.t.failed ? 'Could not read this file' : 'Analysing…', 8 * dpr, mid);
      return;
    }
    const n = w.w[0].length,
      per = (f / PX / dpr) * w.fps,
      pk = [0, 1, 2].map(() => new Float32Array(W)),
      gs = new Float32Array(W * 3);
    for (let x = 0; x < W; x++) {
      const p = sec(x) * w.fps,
        a = Math.floor(p),
        b = Math.max(a + 1, Math.floor(p + per)),
        g = mix.gains(j, m.s + (v0 + x / dpr) / PX);
      for (let k = 0; k < 3; k++) {
        const A = w.w[k];
        let v;
        if (per < 1) v = (A[a] || 0) * (1 - (p - a)) + (A[a + 1] || 0) * (p - a);
        else {
          let mx = 0,
            su = 0;
          for (let i = Math.max(0, a); i < b && i < n; i++) {
            su += A[i];
            if (A[i] > mx) mx = A[i];
          }
          v = mx * 0.4 + (su / (b - a)) * 0.6;
        }
        pk[k][x] = Math.pow(v / 99, 1.3);
        gs[x * 3 + k] = g[k] * g[3];
      }
    }
    [
      ['#2f6bff', 0.46],
      ['#ff9a1f', 0.33],
      ['#f4f4f4', 0.2],
    ].forEach(([col, sc], k) => {
      c.beginPath();
      c.moveTo(0, mid);
      for (let x = 0; x < W; x++) c.lineTo(x, mid - pk[k][x] * gs[x * 3 + k] * H * sc);
      for (let x = W - 1; x >= 0; x--) c.lineTo(x, mid + pk[k][x] * gs[x * 3 + k] * H * sc);
      c.closePath();
      c.fillStyle = col;
      c.fill();
    });
    // Beats, bars, 8s, and the 32s brightest with their number
    const g = m.t.grid || 0,
      bw = (bt / f) * PX,
      line = (x, style, wd = dpr) => {
        c.fillStyle = style;
        c.fillRect(x, 0, wd, H);
      };
    for (let k = Math.ceil((sec(0) - g) / bt); g + k * bt <= sec(W); k++) {
      const bar = k % 4 === 0;
      if (bar ? bw * 4 >= 7 : bw >= 9) line(px(g + k * bt), bar ? 'rgba(255,255,255,.26)' : 'rgba(255,255,255,.1)');
    }
    if (bw * 8 >= 12)
      marks(m.t, 8).forEach(l => {
        const x = px(l);
        if (x >= 0 && x <= W) line(x, 'rgba(255,255,255,.42)');
      });
    c.font = `700 ${10 * dpr}px ${FONT}`;
    P.forEach((l, i) => {
      const x = px(l);
      if (x < -40 * dpr || x > W) return;
      line(x - dpr / 2, '#fff', 2 * dpr);
      if (bw * 32 < 20) return;
      const s = String(i + 1);
      c.fillRect(x, 0, c.measureText(s).width + 6 * dpr, 13 * dpr);
      c.fillStyle = '#000';
      c.fillText(s, x + 3 * dpr, 10 * dpr);
    });
  }

  #transition() {
    const { app } = this,
      { mix, sel } = app,
      m = mix.clips[sel];
    if (!m) {
      $('trx').innerHTML = '';
      return;
    }
    $('trx').innerHTML =
      `<span class="lbl">${sel}→${sel + 1}</span><span class="seg">${[4, 8, 16, 32, 64].map(b => `<button class="${m.ov === b ? 'on' : ''}" data-b="${b}" title="Transition length: ${b * 4} beats">${b * 4}</button>`).join('')}</span><span class="seg">${Object.keys(
        MODES,
      )
        .map(k => `<button class="${m.mode === k ? 'on' : ''}" data-m="${k}">${k.toUpperCase()}</button>`)
        .join('')}</span><button id="hear" title="Play this transition">▶ PREVIEW</button>`;
    $('trx').onclick = e => {
      const b = e.target.closest('button');
      if (!b) return;
      if (b.id === 'hear') return app.preview(app.sel);
      if (b.dataset.b) {
        app.player.stop();
        mix.setOverlap(app.sel, +b.dataset.b);
      } else {
        mix.clips[app.sel].mode = b.dataset.m;
        app.player.recurve();
      }
      app.changed();
    };
  }

  // One entry for every press on the timeline: buttons, trims, slides, the swap line, and plain clicks
  #down(e) {
    const { app } = this,
      { mix } = app,
      T = s => e.target.closest(s),
      clip = T('.clip'),
      j = clip ? +clip.dataset.j : +(T('.ov,.sw')?.dataset.j ?? -1);
    if (e.button || !mix.clips.length) return;
    e.preventDefault();
    document.activeElement?.blur?.();
    const act = T('u,.x');
    if (act) {
      act.onclick = () =>
        act.matches('.x')
          ? app.remove(j)
          : act.dataset.mv
            ? app.move(j, +act.dataset.mv)
            : app.nudge(j, +act.dataset.n * (e.shiftKey ? 1 : 4));
      return;
    }
    if (T('#ruler')) {
      const go = v => {
        app.head = Math.max(0, Math.min(mix.total, this.at(v.clientX)));
        this.playhead();
      };
      const dbl = this.#double(e);
      go(e);
      return listen(go, () => app.seek(app.head, dbl));
    }
    const m = mix.clips[j],
      x0 = e.clientX,
      tm = T('.tm'),
      sw = T('.sw');
    let moved = false,
      move = null,
      done = null;
    if (sw) {
      const s0 = m.swap * mix.len(m);
      move = (d, big) => {
        mix.setSwap(j, s0 + d, big);
        app.player.recurve();
      };
    } else if (tm) {
      const left = tm.matches('.l'),
        v0 = left ? m.inP : m.outP,
        r = mix.rate(m.t),
        s0 = m.s,
        before = mix.around(j);
      move = (d, big) => {
        mix.trim(j, left, v0 + d * r, big);
        // The sound stays where it is on the screen and the edge follows the pointer
        if (left) this.#hold(((m.inP - v0) / r + s0 - m.s) * this.px);
      };
      done = () => {
        mix.settle(j, before);
        const x = this.shift;
        this.#hold(0);
        this.draw();
        this.scroll(this.el.scrollLeft - x);
      };
    } else if (clip && j) {
      const s0 = m.s;
      move = (d, big) => mix.slide(j, s0 + d, big);
    }
    listen(
      v => {
        if (!moved && Math.abs(v.clientX - x0) <= 3) return;
        if (!move) return;
        if (!moved) {
          moved = true;
          if (!sw) app.player.stop();
          if (j) app.sel = j;
          document.body.style.cursor = clip && !tm ? 'grabbing' : 'ew-resize';
        }
        move((v.clientX - x0) / this.px, v.shiftKey);
        this.draw();
      },
      v => {
        document.body.style.cursor = '';
        if (moved) {
          done?.();
          return app.changed();
        }
        if (tm || sw) return;
        if (j >= 0) app.sel = Math.max(1, Math.min(j, mix.clips.length - 1));
        const dbl = this.#double(v),
          x = this.at(v.clientX);
        this.draw();
        app.seek(x, dbl);
      },
    );
  }
  #hold(px) {
    this.shift = px;
    this.in.style.transform = px ? `translateX(${px}px)` : '';
  }
  #double(e) {
    const d = e.timeStamp - this.lastClick < 350;
    this.lastClick = d ? -1e9 : e.timeStamp;
    return d;
  }

  // Where a track dragged from the list would land: {i: index, x: marker}, or null when the pointer is elsewhere
  dropAt(x, y) {
    const r = this.el.getBoundingClientRect(),
      C = this.app.mix.clips;
    if (x < r.left || x > r.right || y < r.top || y > r.bottom) return null;
    if (!C.length) return { i: 0, x: LEFT };
    const s = this.at(x);
    let i = C.findIndex(m => s < (m.s + m.e) / 2);
    if (i < 0) i = C.length;
    const a = C[i - 1],
      b = C[i];
    return { i, x: this.X(a && b ? (b.s + a.e) / 2 : a ? a.e : 0) };
  }
  mark(d) {
    this.drop = d;
    this.in.querySelector('.drop')?.remove();
    this.el.classList.toggle('over', !!d);
    if (d) this.in.insertAdjacentHTML('beforeend', `<div class="drop" style="left:${d.x}px"></div>`);
  }
}
