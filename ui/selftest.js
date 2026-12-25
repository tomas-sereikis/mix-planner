// Runs inside the built app when it is started with MIXPLANNER_SELFTEST=1 and its own MIXPLANNER_DATA folder
import { get, post, coverUrl } from './api.js';
const wait = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, ms = 30000) => {
  const t = Date.now();
  while (!f()) {
    if (Date.now() - t > ms) throw new Error('timeout: ' + f);
    await wait(50);
  }
};
export async function run(app) {
  const out = { engine: navigator.userAgent, origin: location.href, checks: {} },
    ok = (k, v) => (out.checks[k] = v);
  const errors = [];
  addEventListener('error', e => errors.push(e.message));
  addEventListener('unhandledrejection', e => errors.push(String(e.reason)));
  addEventListener('securitypolicyviolation', e => errors.push('CSP ' + e.violatedDirective + ' ' + e.blockedURI));
  try {
    ok('library', app.lib.size);
    const T = [...app.lib.values()]
      .filter(t => t.bpm > 140 && t.bpm < 156 && t.key && t.grid && t.len > 150 && t.file.endsWith('.flac'))
      .slice(0, 3);
    T.forEach(t => app.add(t));
    await until(() => app.mix.clips.every(m => app.waves.get(m.t.file)));
    ok(
      'on the 32',
      app.mix.clips.map((_, j) => (j ? app.mix.off32(j) : 0)),
    );
    let covers = 0;
    for (const t of [...app.lib.values()].slice(0, 12)) {
      const img = new Image();
      img.src = coverUrl(t);
      await img.decode().then(
        () => covers++,
        () => {},
      );
    }
    ok('covers of 12', covers);
    app.seek(app.mix.clips[1].s - 2, true);
    await until(() => app.player.playing);
    const a = app.head,
      p = app.player.pos;
    await wait(3000);
    ok('played seconds in 3 s', +(app.head - a).toFixed(2));
    ok('sound seconds in 3 s', +(app.player.pos - p).toFixed(2));
    ok('context', app.player.ctx.state + ' ' + document.visibilityState);
    ok('decks sounding', app.player.run.ch.size);
    dispatchEvent(new KeyboardEvent('keydown', { key: ' ' }));
    ok('space stops', !app.player.playing);
    app.br.audition(0);
    await until(() => app.br.listen.playing);
    await wait(500);
    ok('listen', app.br.listen.pos > 1);
    app.br.listen.stop();
    app.changed();
    await app.flush();
    await wait(500);
    const list = await get('/mixes');
    ok('saved tracks', list[0]?.tracks);
    ok('opened tracks', (await get('/mix', { id: list[0].id })).clips.length);
    ok('styles', getComputedStyle(document.body).display === 'grid' && document.querySelector('.clip').style.left !== '');
    ok('pinch events', 'ongesturestart' in window || 'GestureEvent' in window);
    ok('fits', document.getElementById('bar').scrollWidth <= document.getElementById('bar').clientWidth);
  } catch (e) {
    errors.push(e.message);
  }
  out.errors = errors;
  app.tl.fit();
  await post('/selftest', out);
}
