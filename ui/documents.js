// The open mix as a document: edits, undo, saving, and the menu of all mixes
import * as api from './api.js';
import { $, esc, say, store } from './dom.js';
import { Mix } from './model.js';

export function documents(app) {
  const { player, tl, br } = app;
  const snap = () => JSON.stringify({ name: app.name, ...app.mix.toJSON() });
  let last = snap(),
    saveT,
    saving = Promise.resolve();
  // Call after every finished edit
  app.changed = () => {
    const now = snap();
    if (now !== last) {
      app.undo.push(last);
      if (app.undo.length > 200) app.undo.shift();
      app.redo = [];
      last = now;
      save();
    }
    app.refresh();
  };
  app.refresh = () => {
    app.sel = Math.max(1, Math.min(app.sel, app.mix.clips.length - 1));
    app.head = Math.min(app.head, app.mix.total);
    tl.draw();
    br.render();
    app.warm();
    $('mixbtn').textContent = app.name + ' ▾';
  };
  function save() {
    clearTimeout(saveT);
    saveT = setTimeout(flush, 300);
  }
  function flush() {
    clearTimeout(saveT);
    saveT = 0;
    if (!app.id) app.id = 'mix-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 6);
    store.set('mix', app.id);
    const clips = app.mix.toJSON();
    const doc = { id: app.id, name: app.name, tempo: clips.tempo, clips: [...clips.clips, ...app.missing] };
    return (saving = saving.then(() => api.post('/mix/save', doc)).catch(e => say(e.message, true)));
  }
  const flushPending = () => (saveT ? flush() : saving);
  addEventListener('pagehide', () => {
    if (saveT) flush();
  });
  addEventListener('blur', () => {
    if (saveT) flush();
  });

  function open(doc) {
    const { mix, missing } = Mix.load(doc, f => app.lib.get(f));
    player.stop();
    app.mix = mix;
    app.missing = missing;
    app.name = doc.name || 'New mix';
    mix.clips.forEach(m => app.analyse(m.t));
    if (missing.length)
      say(
        `${missing.length} track${missing.length > 1 ? 's are' : ' is'} not in the library: ${missing.map(m => m.title).join(', ')}`,
        true,
      );
  }
  function history(from, to) {
    if (!from.length) return;
    to.push(last);
    last = from.pop();
    const doc = JSON.parse(last),
      missing = app.missing;
    open(doc);
    app.missing = missing;
    br.follow();
    app.refresh();
    save();
  }
  const undo = () => history(app.undo, app.redo),
    redo = () => history(app.redo, app.undo);

  app.add = (t, at = app.mix.clips.length) => {
    if (!t.bpm) return say(`${t.title} has no BPM yet. Analyse it in Traktor first`);
    player.stop();
    const m = app.mix.add(t, at);
    app.analyse(t);
    app.sel = Math.max(1, at);
    br.follow();
    app.changed();
    tl.show(m.s);
  };
  app.remove = j => {
    player.stop();
    app.mix.remove(j);
    br.follow();
    app.changed();
  };
  app.move = (j, by) => {
    player.stop();
    const k = app.mix.move(j, by);
    app.sel = Math.max(1, k);
    br.follow();
    app.changed();
  };

  /* ---------- the menu of mixes ---------- */
  async function load(id) {
    await flushPending();
    const doc = await api.get('/mix', { id });
    open(doc);
    app.id = id;
    store.set('mix', id);
    begin();
    tl.fit();
  }
  function begin() {
    app.undo = [];
    app.redo = [];
    last = snap();
    app.head = 0;
    app.sel = 1;
    br.follow();
    app.refresh();
  }
  async function fresh() {
    await flushPending();
    player.stop();
    app.mix = new Mix();
    app.missing = [];
    app.id = null;
    app.name = 'New mix';
    begin();
  }
  let pop = null;
  const closePop = () => {
    pop?.remove();
    pop = null;
  };
  async function menu() {
    if (pop) return closePop();
    await flushPending();
    const list = await api.get('/mixes').catch(e => (say(e.message), []));
    pop = document.createElement('div');
    pop.className = 'pop';
    const r = $('mixbtn').getBoundingClientRect();
    pop.style.left = r.left + 'px';
    pop.style.top = r.bottom + 4 + 'px';
    pop.innerHTML =
      `<input id="mixname" value="${esc(app.name)}" title="Name of this mix" maxlength="80"><div class="it" data-a="new">New mix</div><div class="it" data-a="copy">Duplicate</div>` +
      (app.id ? '<div class="it danger" data-a="del">Delete this mix</div>' : '') +
      (list.length ? '<hr>' : '') +
      list
        .map(
          m =>
            `<div class="it ${m.id === app.id ? 'on' : ''}" data-id="${esc(m.id)}">${esc(m.name)}<span>${m.tracks} track${m.tracks === 1 ? '' : 's'}</span></div>`,
        )
        .join('');
    document.body.append(pop);
    const name = $('mixname');
    name.onchange = () => {
      app.name = name.value.trim() || 'New mix';
      app.changed();
    };
    name.onkeydown = e => {
      e.stopPropagation();
      if (e.key === 'Enter') {
        name.blur();
        closePop();
      }
      if (e.key === 'Escape') closePop();
    };
    pop.onclick = async e => {
      const it = e.target.closest('.it');
      if (!it) return;
      if (it.dataset.a === 'del' && !it.dataset.sure) {
        it.dataset.sure = 1;
        it.textContent = `Click again to delete “${app.name}”`;
        return;
      }
      closePop();
      try {
        if (it.dataset.id) await load(it.dataset.id);
        else if (it.dataset.a === 'new') await fresh();
        else if (it.dataset.a === 'copy') {
          await flushPending();
          app.id = null;
          app.name += ' copy';
          last = snap();
          await flush();
          app.refresh();
        } else {
          player.stop();
          await flushPending();
          await api.post('/mix/delete', null, { id: app.id });
          await fresh();
        }
      } catch (err) {
        say(err.message);
      }
    };
  }
  $('mixbtn').onclick = menu;
  addEventListener(
    'mousedown',
    e => {
      if (pop && !e.target.closest('.pop,#mixbtn')) {
        if (document.activeElement === $('mixname')) $('mixname').blur();
        closePop();
      }
    },
    true,
  );

  return { undo, redo, load, begin, flush: flushPending, closeMenu: closePop };
}
