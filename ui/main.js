import * as api from './api.js';
import { $, say, store } from './dom.js';
import { closeDropdown } from './dropdown.js';
import { documents } from './documents.js';
import { Mix, shiftGrid } from './model.js';
import { Player } from './player.js';
import { Timeline } from './timeline.js';
import { Browser } from './browser.js';

const app = {
  lib: new Map(),
  mix: new Mix(),
  id: null,
  name: 'New mix',
  missing: [],
  sel: 1,
  head: 0,
  waves: new Map(),
  undo: [],
  redo: [],
};
const player = (app.player = new Player({ onState: state, onError: e => say(e.message) }));
const tl = (app.tl = new Timeline(app)),
  br = (app.br = new Browser(app));

/* ---------- playback ---------- */
let retune = 0,
  warming = 0;
// The tracks at the playhead and at the selected transition
app.warm = () => {
  clearTimeout(warming);
  warming = setTimeout(() => {
    const near = app.mix.clips.filter((m, j) => (m.s <= app.head + 0.5 && m.e > app.head) || j === app.sel - 1 || j === app.sel);
    player.warm(
      app.mix,
      near.map(m => m.t),
    );
  }, 400);
};
function state() {
  if (player.active) {
    app.br?.listen.stop();
    clearTimeout(retune);
    retune = 0;
  } else app.warm();
  $('play').textContent = player.loading ? '…' : player.playing ? '■' : '▶';
  $('play').classList.toggle('go', player.playing);
  if (player.playing) requestAnimationFrame(tick);
}
function tick() {
  if (!player.playing) return;
  app.head = Math.min(player.pos, app.mix.total);
  tl.playhead(true);
  requestAnimationFrame(tick);
}
function toggle() {
  if (player.active) return player.stop();
  if (!app.mix.clips.length) return;
  if (app.head >= app.mix.total - 0.1) app.head = 0;
  player.play(app.mix, app.head);
}
function seek(x, start) {
  app.head = Math.max(0, Math.min(app.mix.total, x));
  tl.playhead();
  if (player.active || start) player.play(app.mix, app.head);
  else app.warm();
}
app.preview = j => {
  const x = Math.max(0, app.mix.clips[j].s - 4 * app.mix.bar);
  app.head = x;
  tl.show(x);
  player.play(app.mix, x);
};
// Cut at the playhead, by ear: playing goes on from the cut
function cut(left) {
  const { mix } = app,
    on = player.active;
  if (!mix.clips.length) return;
  const j = mix.cut(left, app.head);
  if (j < 0) return say('A track keeps at least 32 beats: move the playhead further');
  player.stop();
  if (left) app.head = mix.clips[j].s;
  app.changed();
  tl.show(app.head);
  if (on) player.play(mix, app.head);
}
$('cutl').onclick = () => cut(true);
$('cutr').onclick = () => cut(false);
$('play').onclick = toggle;
const setFollow = on => {
  app.follow = on;
  $('follow').classList.toggle('on', on);
  store.set('follow', on ? 1 : 0);
  if (on) tl.playhead(true);
};
app.setFollow = setFollow;
$('follow').onclick = () => setFollow(!app.follow);

/* ---------- analysis ---------- */
const decode = s => Uint8Array.from(atob(s), c => c.charCodeAt(0));
app.analyse = async t => {
  if (app.waves.has(t.file)) return;
  app.waves.set(t.file, null);
  try {
    const { wave, fps, ...a } = await api.get('/analysis', { f: t.file });
    Object.assign(t, a);
    app.waves.set(t.file, { fps, w: wave.map(decode) });
    app.mix.regrid(t);
    // Lengths may have changed under a playing mix
    if (player.active && app.mix.clips.some(m => m.t === t && !player.run?.ch.has(app.mix.clips.indexOf(m)))) player.recurve();
  } catch (e) {
    app.waves.delete(t.file);
    t.failed = e.message;
    say(`${t.title}: ${e.message}`);
  }
  tl.draw();
};
app.nudge = (j, beats) => {
  const t = app.mix.clips[j].t;
  player.stop();
  shiftGrid(t, beats);
  app.mix.regrid(t);
  api.post('/grid', { file: t.file, grid: t.grid, phrases: t.phrases }).catch(e => say(e.message));
  app.changed();
};

const docs = documents(app);

/* ---------- master tempo ---------- */
function setMaster(v) {
  const was = app.mix.bpm,
    re = player.active || retune;
  player.stop();
  app.mix.tempo = v >= 60 && v <= 220 ? Math.round(v * 100) / 100 : null;
  app.mix.layout();
  app.head *= was / app.mix.bpm;
  app.changed();
  // Several quick steps make one new start
  clearTimeout(retune);
  retune = re ? setTimeout(() => player.play(app.mix, app.head), 350) : 0;
}
$('mbpm').onchange = e => {
  const v = parseFloat(e.target.value.replace(',', '.'));
  e.target.blur();
  setMaster(v);
};
$('mbpm').onfocus = e => e.target.select();
$('mbpm').onkeydown = e => {
  if (e.key === 'Enter') e.target.blur();
};
$('bm').onclick = () => setMaster(app.mix.bpm - 0.5);
$('bp').onclick = () => setMaster(app.mix.bpm + 0.5);

/* ---------- keyboard ---------- */
addEventListener('keydown', e => {
  const typing = e.target.matches?.('input'),
    k = e.key,
    cmd = e.metaKey || e.ctrlKey;
  if (k === 'Escape') {
    docs.closeMenu();
    closeDropdown();
    if (typing) {
      if (e.target.id === 'q') {
        e.target.value = '';
        br.reset();
      }
      e.target.blur();
    }
    return;
  }
  if (cmd && k.toLowerCase() === 'z' && !typing) {
    e.preventDefault();
    return e.shiftKey ? docs.redo() : docs.undo();
  }
  if (cmd && k.toLowerCase() === 'f') {
    e.preventDefault();
    return $('q').select();
  }
  if (cmd || e.altKey || (typing && e.target.id !== 'q') || e.target.matches?.('select')) return;
  const act = {
    ArrowDown: () => br.move(1),
    ArrowUp: () => br.move(-1),
    Enter: () => br.addCurrent(),
    ...(typing
      ? {}
      : {
          ' ': toggle,
          '+': () => tl.zoom(1.8),
          '=': () => tl.zoom(1.8),
          '-': () => tl.zoom(1 / 1.8),
          i: () => cut(true),
          I: () => cut(true),
          o: () => cut(false),
          O: () => cut(false),
          f: () => setFollow(!app.follow),
          F: () => setFollow(!app.follow),
          ArrowRight: () => br.key(1),
          ArrowLeft: () => br.key(-1),
          m: () => br.key(0),
          M: () => br.key(0),
        }),
  }[k];
  if (act) {
    e.preventDefault();
    if (!(e.repeat && (k === ' ' || k === 'Enter'))) act();
  }
});
// A focused button would otherwise also react to Space and Enter
addEventListener('mouseup', () => {
  if (document.activeElement?.matches('button')) document.activeElement.blur();
});

/* ---------- start ---------- */
async function library() {
  say('Reading the library…', true);
  const r = await api.get('/library');
  const old = app.lib;
  // Keep the objects clips already point to
  app.lib = new Map(
    r.tracks.map(t => {
      const o = old.get(t.file);
      return [t.file, o ? Object.assign(o, app.waves.get(t.file) ? { stars: t.stars, plays: t.plays, key: t.key } : t) : t];
    }),
  );
  say(r.note || '', !!r.note);
  br.library();
  return r;
}
$('reload').onclick = () =>
  library()
    .then(app.refresh)
    .catch(e => say(e.message, true));
app.ready = (async () => {
  setFollow(store.get('follow') !== '0');
  tl.height(+store.get('th') || 250);
  try {
    const r = await library();
    const id = store.get('mix'),
      list = await api.get('/mixes'),
      pick = list.find(m => m.id === id) || list[0];
    if (pick) await docs.load(pick.id);
    else docs.begin();
    if (r.selftest) import('./selftest.js').then(m => m.run(app));
  } catch (e) {
    say(e.message, true);
    docs.begin();
  }
})();
Object.assign(app, { seek, toggle, flush: docs.flush });
window.mixPlanner = app;
