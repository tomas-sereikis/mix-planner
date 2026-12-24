// The library list: what fits after the last track, filters, quick listening and dragging into the mix
import { $, esc, say } from './dom.js';
import { coverUrl } from './api.js';
import { dropdown } from './dropdown.js';
import { fitting, plain } from './matching.js';
import { rel, splitKey } from './model.js';
import { Audition } from './player.js';

const COLS = [
  ['#'],
  [''],
  ['Title', 't'],
  ['BPM', 'bpm'],
  ['Key', 'key'],
  ['Rating', 'stars'],
  ['Plays', 'plays'],
  ['Year', 'year'],
  ['Added', 'added'],
  ['Folder', 'folder'],
];
const MAX = 400,
  DAY = 86400;
const date = s => (s ? new Date(s * 1000).toISOString().slice(0, 10) : '');

export class Browser {
  all = true;
  kn = 1;
  km = 'm';
  bpm = 128;
  tol = 6;
  cur = 0;
  res = [];
  sort = 'match';
  constructor(app) {
    this.app = app;
    this.listen = new Audition(app.player, { onState: () => this.#listening(), onError: e => say(e.message) });
    for (const id of ['q', 'yr', 'ad', 'st'])
      $(id).addEventListener(id === 'q' ? 'input' : 'change', e => {
        this.reset();
        if (id !== 'q') e.target.blur();
      });
    this.lists = ['yr', 'ad', 'st'].map(id => dropdown($(id)));
    $('allk').onclick = () => {
      this.all = !this.all;
      this.reset();
    };
    $('keys').onclick = e => {
      const k = e.target.dataset.k;
      if (k) {
        [this.kn, this.km] = splitKey(k);
        this.all = false;
        this.reset();
      }
    };
    $('tol').onclick = e => {
      if (e.target.dataset.t) {
        this.tol = +e.target.dataset.t;
        this.all = false;
        this.reset();
      }
    };
    $('cols').onclick = e => {
      const k = e.target.closest('[data-k]')?.dataset.k;
      if (k) {
        this.sort = this.sort === k ? 'match' : k;
        this.reset();
      }
    };
    $('rows').addEventListener('mousedown', e => this.#down(e));
    $('rows').addEventListener('dblclick', e => {
      if (e.target.closest('.rw') && !e.target.closest('.cv,.seek')) this.addCurrent();
    });
    addEventListener('keydown', e => {
      if ((e.key === 'p' || e.key === 'P') && !e.metaKey && !e.ctrlKey && !e.target.matches?.('input,select')) {
        e.preventDefault();
        this.audition(this.cur);
      }
    });
  }
  library() {
    const T = [...this.app.lib.values()],
      keep = [$('yr').value, $('st').value],
      now = new Date().getFullYear();
    T.forEach(t => (t.find ??= plain(`${t.artist} ${t.title} ${t.file.split('/').pop()}`)));
    $('yr').innerHTML =
      `<option value="0">All</option><option value="${now}">${now}</option><option value="${now - 1}">${now - 1} and newer</option><option value="${now - 5}">${now - 5} and newer</option><option value="-2010">Classics, up to 2010</option>`;
    $('st').innerHTML =
      '<option value="">All</option>' +
      [...new Set(T.map(t => t.folder))]
        .filter(Boolean)
        .sort()
        .map(f => `<option>${esc(f)}</option>`)
        .join('');
    if (keep[0]) $('yr').value = keep[0];
    if (keep[1]) $('st').value = keep[1];
    this.lists.forEach(show => show());
  }
  // Point the list at the last track of the mix
  follow() {
    const t = this.app.mix.clips.at(-1)?.t;
    this.all = !t;
    if (t) {
      if (t.key) [this.kn, this.km] = splitKey(t.key);
      this.bpm = t.bpm;
    }
    this.cur = 0;
  }
  reset() {
    this.cur = 0;
    this.render();
    $('rows').scrollTop = 0;
  }
  key(d) {
    if (d) this.kn = ((this.kn + d + 11) % 12) + 1;
    else this.km = this.km === 'm' ? 'd' : 'm';
    this.all = false;
    this.reset();
  }
  move(d) {
    this.#select(Math.max(0, Math.min(this.res.length - 1, this.cur + d)));
    $('rows').children[this.cur]?.scrollIntoView({ block: 'nearest' });
    // While listening, the arrows flip through the list by ear
    if (this.listen.track) this.audition(this.cur);
  }
  #select(i) {
    $('rows').children[this.cur]?.classList.remove('cur');
    this.cur = i;
    $('rows').children[i]?.classList.add('cur');
  }
  addCurrent() {
    const x = this.res[this.cur];
    if (x) {
      this.listen.stop();
      this.app.add(x.t);
    }
  }
  audition(i) {
    const t = this.res[i]?.t;
    if (!t) return;
    this.#select(i);
    if (this.listen.track === t) this.listen.stop();
    else this.listen.play(t);
  }

  render() {
    const { app, all, tol } = this,
      ck = this.kn + this.km,
      B = app.mix.clips.length ? app.mix.clips.at(-1).t.bpm : this.bpm;
    this.bpm = B;
    $('allk').classList.toggle('on', all);
    $('keys').innerHTML = ['m', 'd']
      .flatMap(m =>
        Array.from({ length: 12 }, (_, i) => {
          const k = i + 1 + m,
            r = all ? 9 : rel(ck, k);
          return `<div class="kb ${['c', 'n', 'e'][r] ?? ''}" data-k="${k}">${k}</div>`;
        }),
      )
      .join('');
    $('bpmv').textContent = all ? 'any' : `${Math.round(B * (1 - tol / 100))}–${Math.round(B * (1 + tol / 100))}`;
    $('tol').innerHTML = [3, 6, 10]
      .map(v => `<button style="flex:1" class="${!all && v === tol ? 'on' : ''}" data-t="${v}">±${v}%</button>`)
      .join('');
    let R = fitting(app.lib.values(), {
      key: all ? null : ck,
      bpm: B,
      tol: all ? null : tol,
      text: $('q').value,
      year: +$('yr').value,
      since: +$('ad').value && Date.now() / 1000 - $('ad').value * DAY,
      folder: $('st').value,
      used: new Set(app.mix.clips.map(m => m.t)),
      sort: this.sort,
    });
    const found = R.length;
    this.res = R = R.slice(0, MAX);
    this.cur = Math.max(0, Math.min(this.cur, R.length - 1));
    $('count').textContent = found > MAX ? `${MAX} of ${found}` : `${found} track${found === 1 ? '' : 's'}`;
    const head = (n, k) => `<span class="${this.sort === k ? 's' : ''}" data-k="${k}">${n}${this.sort === k ? ' ▾' : ''}</span>`;
    $('cols').innerHTML = COLS.map(
      ([n, k]) =>
        `<div class="${['bpm', 'plays', 'year'].includes(k) ? 'r' : ''}" ${k === 't' ? 'style="margin-left:12px"' : ''}>${k === 't' ? head('Title', 't') + ' &nbsp;/&nbsp; ' + head('Artist', 'a') : k ? head(n, k) : n}</div>`,
    ).join('');
    const fresh = Date.now() / 1000 - 30 * DAY;
    $('rows').innerHTML =
      R.map(
        ({ t, r }, i) =>
          `<div class="rw ${i === this.cur ? 'cur' : ''} ${t.bpm ? '' : 'off'}" data-i="${i}"><div class="dm num">${i + 1}</div><div class="cv" title="Listen (P)"><img loading="lazy" decoding="async" draggable="false" alt="" src="${esc(coverUrl(t))}"><i class="pb">▶</i></div><div class="ta"><div class="t1">${esc(t.title)}${t.added > fresh ? '<span class="new">NEW</span>' : ''}</div><div class="t2">${esc(t.artist)}</div></div><div class="r num">${t.bpm ? t.bpm.toFixed(1) : '—'}</div><div class="kc ${r < 2 ? 'g' : r === 2 ? 'y' : ''}">${esc(t.key || '—')}</div><div class="st">${'★'.repeat(t.stars)}<i>${'★'.repeat(5 - t.stars)}</i></div><div class="r num dm">${t.plays || ''}</div><div class="r num dm">${t.year || ''}</div><div class="num dm">${date(t.added)}</div><div class="dm">${esc(t.folder)}</div></div>`,
      ).join('') ||
      `<div class="empty">${app.lib.size ? 'No tracks. Widen the BPM range, change the key or press ALL.' : 'The library is empty.'}</div>`;
    $('rows')
      .querySelectorAll('img')
      .forEach(i => (i.onerror = () => i.remove()));
    this.#listening();
  }

  // Marks the row being listened to and shows how far it is; a click on the strip jumps there
  #listening() {
    const L = this.listen,
      rows = $('rows');
    rows.querySelectorAll('.lis').forEach(r => {
      r.classList.remove('lis');
      r.querySelector('.pb').textContent = '▶';
      r.querySelector('.seek')?.remove();
    });
    const i = L.track ? this.res.findIndex(x => x.t === L.track) : -1,
      row = i >= 0 && rows.children[i];
    if (!row) return;
    row.classList.add('lis');
    row.querySelector('.pb').textContent = L.loading ? '…' : '■';
    row.insertAdjacentHTML('beforeend', '<div class="seek" title="Click to jump"><i></i></div>');
    const bar = row.querySelector('.seek i'),
      t = L.track;
    const tick = () => {
      if (L.track !== t || !bar.isConnected) return;
      bar.style.width = (L.pos / (L.len || 1)) * 100 + '%';
      requestAnimationFrame(tick);
    };
    tick();
  }

  #down(e) {
    const row = e.target.closest('.rw');
    if (!row || e.button) return;
    e.preventDefault();
    document.activeElement?.blur?.();
    const i = +row.dataset.i,
      { t } = this.res[i],
      { tl } = this.app;
    const seek = e.target.closest('.seek');
    if (seek) {
      const r = seek.getBoundingClientRect();
      return void this.listen.play(t, Math.max(0, Math.min(0.99, (e.clientX - r.left) / r.width)));
    }
    this.#select(i);
    const cover = e.target.closest('.cv');
    let ghost = null;
    const move = v => {
      if (!ghost) {
        if (Math.hypot(v.clientX - e.clientX, v.clientY - e.clientY) < 5) return;
        if (!t.bpm) {
          up();
          return say(`${t.title} has no BPM yet. Analyse it in Traktor first`);
        }
        ghost = document.createElement('div');
        ghost.className = 'ghost';
        ghost.innerHTML = `${row.querySelector('.cv img')?.outerHTML ?? ''}<b>${esc(t.title)}</b><span>${esc(t.artist)}</span>`;
        document.body.append(ghost);
      }
      ghost.style.transform = `translate(${v.clientX + 12}px,${v.clientY + 8}px)`;
      tl.mark(tl.dropAt(v.clientX, v.clientY));
    };
    const key = v => {
      if (v.key === 'Escape') up();
    };
    const up = v => {
      removeEventListener('mousemove', move);
      removeEventListener('mouseup', up);
      removeEventListener('keydown', key, true);
      const d = tl.drop,
        dragged = !!ghost;
      ghost?.remove();
      tl.mark(null);
      if (!v) return;
      if (dragged) {
        if (d) {
          this.listen.stop();
          this.app.add(t, d.i);
        }
      } else if (cover) this.audition(i);
    };
    addEventListener('mousemove', move);
    addEventListener('mouseup', up);
    addEventListener('keydown', key, true);
  }
}
