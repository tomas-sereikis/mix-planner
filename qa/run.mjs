// Drives the real UI in WebKit (the engine the app uses) against the real library, with its own empty data folder.
import { webkit } from 'playwright';
import { spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, rmSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const root = new URL('..', import.meta.url).pathname,
  data = mkdtempSync(join(tmpdir(), 'mix-qa-')),
  port = 8790 + Math.floor(Math.random() * 100);
const shots = join(root, 'qa/shots');
mkdirSync(shots, { recursive: true });
const server = spawn(join(root, 'src-tauri/target/debug/dev-server'), [String(port)], {
  env: { ...process.env, MIXPLANNER_DATA: data },
  stdio: ['ignore', 'pipe', 'inherit'],
});
await new Promise(r => server.stdout.once('data', r));
const browser = await webkit.launch(),
  page = await browser.newPage({ viewport: { width: 1512, height: 900 } });
const errors = [];
let fails = 0,
  n = 0;
page.on('pageerror', e => errors.push(e.message));
page.on('console', m => m.type() === 'error' && !/404/.test(m.text()) && errors.push(m.text()));
const check = (name, ok, info = '') => {
  n++;
  if (!ok) fails++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok && !info ? '' : '  ' + (typeof info === 'string' ? info : JSON.stringify(info))}`);
};
const ev = (f, a) => page.evaluate(f, a);
const S = () =>
  ev(() => {
    const a = mixPlanner;
    return {
      n: a.mix.clips.length,
      head: a.head,
      total: a.mix.total,
      playing: a.player.playing,
      sel: a.sel,
      bpm: a.mix.bpm,
      name: a.name,
      titles: a.mix.clips.map(m => m.t.title),
      clips: a.mix.clips.map((m, j) => ({ s: m.s, e: m.e, in: m.inP, out: m.outP, ov: m.ov, swap: m.swap, off: j ? a.mix.off32(j) : 0 })),
    };
  });
const analysed = () =>
  page.waitForFunction(() => mixPlanner.mix.clips.every(m => mixPlanner.waves.get(m.t.file)), null, { timeout: 60000 });
const playing = () => page.waitForFunction(() => mixPlanner.player.playing, null, { timeout: 30000 });
const wait = ms => page.waitForTimeout(ms);
const box = async s => page.locator(s).first().boundingBox();
async function drag(from, dx, dy = 0, keys) {
  if (keys) await page.keyboard.down(keys);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let i = 1; i <= 6; i++) await page.mouse.move(from.x + (dx * i) / 6, from.y + (dy * i) / 6);
  await page.mouse.up();
  if (keys) await page.keyboard.up(keys);
  await wait(60);
}
// Buttons of a clip show only under the pointer
const clipButton = async (j, what) => {
  const c = await box(`.clip[data-j="${j}"]`);
  await page.mouse.move(c.x + Math.min(120, c.width / 3), c.y + 60);
  await page.locator(`.clip[data-j="${j}"] ${what}`).click();
};
const mid = (b, fy = 0.6) => ({ x: b.x + b.width / 2, y: b.y + b.height * fy });

try {
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.mixPlanner?.lib.size > 0, null, { timeout: 60000 });
  await ev(() => mixPlanner.ready);
  check('library loads', (await ev(() => mixPlanner.lib.size)) > 1000, await page.textContent('#count'));
  check('empty mix shows how to start', await page.isVisible('#blank'));
  await page.screenshot({ path: join(shots, '1-empty.png') });

  // Search, listen, add
  await page.fill('#q', 'rave angel');
  check('search finds a track', (await page.locator('#rows .rw').count()) >= 1, await page.locator('#rows .t1').first().textContent());
  await page.locator('#rows .cv').first().click();
  await page.waitForFunction(() => mixPlanner.br.listen.playing, null, { timeout: 30000 });
  await wait(700);
  const p1 = await ev(() => mixPlanner.br.listen.pos);
  check('quick listen plays without adding', p1 > 10 && (await S()).n === 0, p1.toFixed(1) + 's');
  const sb = await box('.seek');
  await page.mouse.click(sb.x + sb.width * 0.7, sb.y + 5);
  await wait(500);
  const p2 = await ev(() => mixPlanner.br.listen.pos / mixPlanner.br.listen.len);
  check('listen strip jumps', p2 > 0.68 && p2 < 0.75, p2.toFixed(2));
  await page.keyboard.press('p');
  check('P stops listening', !(await ev(() => !!mixPlanner.br.listen.track)));
  await page.keyboard.press('Enter');
  await analysed();
  check('Enter adds', (await S()).n === 1);
  check('list then shows only what fits', (await page.locator('#rows .kc').allTextContents()).length > 0);
  await page.keyboard.press('Escape');
  await page.fill('#q', '');
  await page.locator('#q').blur();

  await page.click('[data-for="st"].dd');
  await page.locator('.pop .it', { hasText: 'Techno_Peak' }).click();
  const folders = await page.locator('#rows .rw > div:last-child').allTextContents();
  check(
    'folder list filters',
    folders.length > 0 && folders.every(f => f === 'Techno_Peak') && !(await page.isVisible('.pop')),
    folders.length,
  );
  await page.click('[data-for="yr"].dd');
  await page.screenshot({ path: join(shots, '4-list.png') });
  await page.keyboard.press('Escape');
  check('Escape closes a list', !(await page.isVisible('.pop')));
  await page.click('[data-for="st"].dd');
  await page.locator('.pop .it').first().click();

  // Drag from the list: after the first track, then in front of it
  const dragRow = async (q, x, y) => {
    await page.fill('#q', q);
    await page.locator('#q').blur();
    const b = await box('#rows .ta');
    await page.mouse.move(b.x + 60, b.y + 15);
    await page.mouse.down();
    await page.mouse.move(b.x + 90, b.y - 30, { steps: 3 });
    await page.mouse.move(x, y, { steps: 6 });
    const ghost = await page.isVisible('.ghost'),
      mark = await page.locator('.drop').count();
    await page.mouse.up();
    await page.fill('#q', '');
    await page.locator('#q').blur();
    return ghost && mark === 1;
  };
  check('drag shows the track and where it lands', await dragRow('nifra madness', 1400, 150));
  await analysed();
  await dragRow('rave till my grave', 1400, 150);
  await analysed();
  await page.click('#zf');
  let s = await S();
  check('dropped at the end', s.n === 3 && /Madness/.test(s.titles[1]) && /Grave/.test(s.titles[2]), s.titles);
  const c1 = await box('.clip[data-j="1"]');
  await dragRow('i feel u feel', c1.x + 40, 150);
  await analysed();
  s = await S();
  check('dropped between two tracks', s.n === 4 && /Feel/.test(s.titles[1]), s.titles);
  await dragRow('obey the code', 700, 700);
  check('dropping back on the list adds nothing', (await S()).n === 4);
  await page.keyboard.press('Meta+z');
  check('undo', (await S()).n === 3);
  await page.keyboard.press('Meta+Shift+z');
  check('redo', (await S()).n === 4);
  await analysed();
  s = await S();
  check(
    'every transition starts on the 32',
    s.clips.every(c => c.off === 0),
    s.clips.map(c => c.off),
  );

  // Timeline edits
  await page.click('#zf');
  await ev(() => mixPlanner.tl.zoom(2));
  await ev(() => mixPlanner.tl.show(mixPlanner.mix.clips[1].s));
  await wait(100);
  s = await S();
  const bar = 240 / s.bpm,
    px = await ev(() => mixPlanner.tl.px);
  let b = await box('.clip[data-j="1"]');
  await drag({ x: b.x + 200, y: b.y + 60 }, bar * px + 2);
  let t = await S();
  check('drag moves a track by 4 beats', Math.abs(t.clips[1].s - s.clips[1].s - bar) < 1e-6 && t.clips[1].off === 4, [
    t.clips[1].s - s.clips[1].s,
    t.clips[1].off,
  ]);
  await drag({ x: b.x + 200, y: b.y + 60 }, 6 * bar * px, 0, 'Shift');
  const u = await S();
  check(
    'Shift drag lands on the 32',
    u.clips[1].off === 0 && Math.abs(u.clips[1].s - s.clips[1].s - 8 * bar) < 1e-6,
    (u.clips[1].s - s.clips[1].s) / bar,
  );
  await page.keyboard.press('Meta+z');
  await page.keyboard.press('Meta+z');
  check('undo restores the position', Math.abs((await S()).clips[1].s - s.clips[1].s) < 1e-6);
  const tl = await box('.clip[data-j="1"] .tm.l');
  await drag(mid(tl), 3 * bar * px);
  t = await S();
  check(
    'trim the start by 12 beats',
    Math.abs((t.clips[1].in - s.clips[1].in) / bar - 3) < 0.05,
    ((t.clips[1].in - s.clips[1].in) / bar).toFixed(2),
  );
  await page.keyboard.press('Meta+z');
  // The edge follows the pointer and the sound under it stays where it was
  const l0 = await box('.clip[data-j="1"] .tm.l');
  await page.mouse.move(l0.x + 4, l0.y + 40);
  await page.mouse.down();
  await page.mouse.move(l0.x + 4 + 16 * bar * px, l0.y + 40, { steps: 5 });
  const l1 = await box('.clip[data-j="1"] .tm.l');
  await page.screenshot({ path: join(shots, '5-cut.png') });
  await page.mouse.up();
  check('the cut edge follows the pointer', Math.abs(l1.x - l0.x - 16 * bar * px) < 3, (l1.x - l0.x - 16 * bar * px).toFixed(1));
  const l2 = await box('.clip[data-j="1"] .tm.l');
  check('and stays there', Math.abs(l2.x - l1.x) < 3, (l2.x - l1.x).toFixed(1));
  await page.keyboard.press('Meta+z');
  const cutAt = f =>
    ev(f => ((mixPlanner.head = mixPlanner.mix.clips[1].s + f * (mixPlanner.mix.clips[1].e - mixPlanner.mix.clips[1].s)), 0), f);
  await cutAt(0.4);
  await page.keyboard.press('i');
  t = await S();
  check(
    'I cuts the start',
    t.clips[1].in > s.clips[1].in + 30 && t.clips[1].off === 0 && Math.abs(t.head - t.clips[1].s) < 0.01,
    t.clips[1],
  );
  await cutAt(0.7);
  await page.click('#cutr');
  t = await S();
  check(
    'CUT ] cuts the end',
    t.clips[1].out < s.clips[1].out - 20 && t.clips.every(c => c.off === 0),
    t.clips.map(c => c.off),
  );
  check('never three tracks at once', t.clips[2].s >= t.clips[0].e - 1e-6 && t.clips[2].ov > 0, [t.clips[0].e, t.clips[2].s]);
  await cutAt(0.1);
  await ev(() => mixPlanner.tl.playhead());
  for (const width of [1660, 1512, 1465, 1400, 1180]) {
    await page.setViewportSize({ width, height: 900 });
    await wait(150);
    const over = await ev(() => {
      const el = document.getElementById('bar');
      return [document.querySelectorAll('.pp').length, el.scrollWidth - el.clientWidth];
    });
    check(`the bar fits ${width} px with two tracks playing`, over[0] === 2 && over[1] <= 0, over);
    await page.screenshot({ path: join(shots, `6-cut-${width}.png`) });
  }
  await page.setViewportSize({ width: 1512, height: 900 });
  await page.keyboard.press('Meta+z');
  await page.keyboard.press('Meta+z');
  t = await S();
  check('cuts can be undone', Math.abs(t.clips[1].in - s.clips[1].in) < 1e-6 && Math.abs(t.clips[1].out - s.clips[1].out) < 1e-6);
  const sw = await box('.sw[data-j="1"] i');
  await drag(mid(sw), bar * px);
  t = await S();
  check(
    'bass line moves by 4 beats',
    Math.abs((t.clips[1].swap - s.clips[1].swap) * s.clips[1].ov - 1) < 1e-6,
    (t.clips[1].swap - s.clips[1].swap) * s.clips[1].ov,
  );
  await ev(() => {
    mixPlanner.sel = 1;
    mixPlanner.tl.draw();
  });
  await page.click('[data-b="16"]');
  check('transition length button', (await S()).clips[1].ov === 16);
  await page.click('[data-m="Blend"]');
  check('mode button', await ev(() => mixPlanner.mix.clips[1].mode === 'Blend'));
  await page.click('[data-m="Bass"]');

  // Zooming with the fingers: the same place stays under the pointer, and the elements under it are kept,
  // otherwise the engine loses the gesture halfway
  await page.click('#zf');
  await wait(100);
  for (const kind of ['gesture', 'wheel']) {
    const z = await ev(async how => {
      const { tl: view, mix } = mixPlanner,
        clip = document.querySelector('.clip[data-j="2"]'),
        x = clip.getBoundingClientRect().left + 60,
        under = () => (view.el.scrollLeft + x - view.el.getBoundingClientRect().left - 16) / view.px,
        frame = () => new Promise(r => requestAnimationFrame(() => r())),
        fire = (type, more) => {
          const e = new Event(type, { bubbles: true, cancelable: true });
          clip.dispatchEvent(Object.assign(e, { clientX: x, ...more }));
          return e.defaultPrevented;
        };
      const t0 = under(),
        px0 = view.px;
      let off = 0,
        slow = 0,
        held = true;
      if (how === 'gesture') held = fire('gesturestart', { scale: 1 });
      for (let i = 1; i <= 40; i++) {
        held &&= how === 'gesture' ? fire('gesturechange', { scale: 1 + i / 10 }) : fire('wheel', { ctrlKey: true, deltaY: -6 });
        await frame();
        off = Math.max(off, Math.abs(under() - t0) * view.px);
        const b = performance.now();
        view.place();
        view.repaint();
        slow = Math.max(slow, performance.now() - b);
      }
      if (how === 'gesture') fire('gestureend', { scale: 5 });
      await frame();
      const r = { grew: view.px / px0, off, slow, held, same: clip.isConnected, tracks: mix.clips.length };
      view.fit();
      return r;
    }, kind);
    check(`${kind} zoom is smooth and stays in place`, z.held && z.same && z.grew > 5 && z.off < 1.5 && z.slow < 16, z);
  }

  // Playing
  await page.click('#zf');
  const ruler = await box('#ruler');
  await page.mouse.click(ruler.x + 400, ruler.y + 10);
  check('one click only moves the playhead', !(await S()).playing && (await S()).head > 10);
  await wait(400);
  await page.mouse.dblclick(ruler.x + 500, ruler.y + 10);
  await playing();
  const h0 = (await S()).head;
  await wait(1000);
  const h1 = (await S()).head;
  check('double click plays from there at real speed', h1 - h0 > 0.8 && h1 - h0 < 1.3, (h1 - h0).toFixed(2));
  b = await box('.clip[data-j="0"]');
  await page.mouse.click(b.x + 100, b.y + 60);
  await wait(900);
  s = await S();
  check('click while playing continues from there', s.playing && s.head < h0, s.head.toFixed(1));
  await page.keyboard.press(' ');
  check('Space stops', !(await S()).playing);
  await page.click('#hear');
  await playing();
  await wait(300);
  check('transition preview', (await S()).head > (await S()).clips[1].s - 8);
  // Follow
  await ev(() => {
    mixPlanner.setFollow(true);
    mixPlanner.tl.zoom(12);
  });
  await wait(1500);
  check(
    'follow keeps the playhead in view',
    await ev(() => {
      const a = mixPlanner,
        v = a.tl.X(a.head) - a.tl.el.scrollLeft;
      return v >= 0 && v <= a.tl.el.clientWidth;
    }),
  );
  await page.mouse.move(700, 150);
  await page.mouse.wheel(1800, 0);
  await wait(300);
  const sc = await ev(() => mixPlanner.tl.el.scrollLeft);
  await wait(1200);
  check(
    'scrolling away is not pulled back',
    (await ev(() => mixPlanner.tl.el.scrollLeft)) === sc && !(await ev(() => mixPlanner.follow)) && (await S()).playing,
  );
  await page.click('#follow');
  await wait(200);
  check(
    'FOLLOW returns to the playhead',
    await ev(() => {
      const a = mixPlanner,
        v = a.tl.X(a.head) - a.tl.el.scrollLeft;
      return a.follow && v >= 0 && v <= a.tl.el.clientWidth;
    }),
  );
  // Live EQ change must not stop the sound
  await page.click('[data-m="Cut"]');
  await wait(200);
  check('changing the mode keeps playing', (await S()).playing);
  await page.click('[data-m="Bass"]');
  await wait(200);
  // Quick listening takes over from the mix
  await page.locator('#rows .cv').nth(1).click();
  await page.waitForFunction(() => mixPlanner.br.listen.playing, null, { timeout: 30000 });
  check('listening stops the mix', !(await S()).playing);
  await page.keyboard.press('ArrowDown');
  await page.waitForFunction(() => mixPlanner.br.listen.playing && mixPlanner.br.cur === 2, null, { timeout: 30000 });
  check('arrows flip through tracks by ear', true);
  await page.keyboard.press(' ');
  await playing();
  check('Space goes back to the mix', !(await ev(() => !!mixPlanner.br.listen.track)));
  await page.keyboard.press(' ');

  // Tempo
  await page.fill('#mbpm', '145');
  await page.keyboard.press('Enter');
  s = await S();
  check('master BPM', s.bpm === 145 && s.clips[1].ov === 16, s.bpm);
  await page.click('#bp');
  check('+0.5', (await S()).bpm === 145.5);
  await page.fill('#mbpm', '');
  await page.keyboard.press('Enter');
  check('empty returns to the first track', Math.abs((await S()).bpm - 150) < 0.01);

  // Sound check: the app's own scheduling rendered offline, kicks measured against the master beat
  await ev(() => {
    const a = mixPlanner;
    for (const bp of [146, 154]) {
      const t = [...a.lib.values()].find(
        t => t.grid > 0.02 && Math.round(t.bpm) === bp && t.folder !== 'OldLibrary' && t.file.endsWith('.flac') && t.len > 150,
      );
      a.add(t);
    }
  });
  await analysed();
  const sync = await ev(async () => {
    const { start } = await import('./player.js'),
      { bytes } = await import('./api.js'),
      { mix } = mixPlanner,
      out = [],
      sr = 22050;
    for (let j = 0; j < mix.clips.length; j++) {
      const m = mix.clips[j],
        dur = m.e - m.s,
        o = new OfflineAudioContext(1, Math.ceil(dur * sr), sr);
      const buf = await o.decodeAudioData(await bytes('/audio', { f: m.t.file, rate: mix.rate(m.t) })),
        from = m.s;
      const flat = Object.create(mix);
      flat.gains = () => [1, 1, 1, 1];
      const f = o.createBiquadFilter();
      f.type = 'bandpass';
      f.frequency.value = 500;
      f.Q.value = 0.5;
      f.connect(o.destination);
      start(o, flat, j, { buffer: buf, out: f, at: 0, from });
      const d = (await o.startRendering()).getChannelData(0),
        h = 64,
        N = Math.floor(d.length / h),
        e = new Float32Array(N),
        bt = 60 / mix.bpm,
        B = 200,
        bins = new Float32Array(B);
      for (let i = 0; i < N; i++) {
        let q = 0;
        for (let k = 0; k < h; k++) q += d[i * h + k] ** 2;
        e[i] = Math.log(Math.sqrt(q / h) + 0.01);
      }
      for (let i = 3; i < N; i++) bins[Math.floor((((from + (i * h) / sr) / bt) % 1) * B) % B] += Math.max(0, e[i] - e[i - 3]);
      let best = 0,
        at = 0;
      for (let i = 0; i < B; i++) {
        let q = 0;
        for (let k = -2; k <= 2; k++) q += bins[(i + k + B) % B];
        if (q > best) {
          best = q;
          at = i;
        }
      }
      let ms = ((at + 0.5) / B) * bt * 1000;
      if (ms > bt * 500) ms -= bt * 1000;
      out.push(Math.round(ms));
    }
    return out;
  });
  await ev(() => mixPlanner.seek(mixPlanner.mix.clips[1].s + 1));
  await wait(6000);
  const began = Date.now();
  await ev(() => mixPlanner.toggle());
  await playing();
  check('a transition made ready starts at once (ms)', Date.now() - began < 700, String(Date.now() - began));
  for (let i = 0; i < 3; i++) await page.click('#bp');
  await playing();
  check('tempo steps while playing go on playing', (await S()).bpm === 151.5 && (await S()).playing);
  await page.keyboard.press(' ');
  await page.fill('#mbpm', '');
  await page.keyboard.press('Enter');
  check('kicks of every track on one beat (ms)', Math.max(...sync) - Math.min(...sync) <= 15, sync);

  // Grid correction survives, on the track
  s = await S();
  await page.click('#zf');
  await clipButton(1, '[data-n="1"]');
  await wait(300);
  t = await S();
  check(
    '32 can be moved by a bar',
    Math.abs((((t.clips[1].in - s.clips[1].in) / (240 / 150)) % 8) - 1) < 0.05,
    t.clips[1].in - s.clips[1].in,
  );

  // Files
  await page.click('#mixbtn');
  await page.fill('#mixname', 'QA <b>set</b>');
  await page.keyboard.press('Enter');
  await ev(() => mixPlanner.flush());
  await wait(300);
  const saved = await S();
  check('mix file on disk', readdirSync(join(data, 'mixes')).filter(f => f.endsWith('.json')).length === 1);
  await page.reload();
  await page.waitForFunction(() => window.mixPlanner?.mix.clips.length > 0, null, { timeout: 60000 });
  await analysed();
  await wait(100);
  s = await S();
  check(
    'reopens the same mix',
    s.n === saved.n &&
      s.name === 'QA <b>set</b>' &&
      Math.abs(s.total - saved.total) < 1e-6 &&
      s.clips.every((c, i) => Object.keys(c).every(k => Math.abs(c[k] - saved.clips[i][k]) < 1e-9)),
    s.clips
      .map((c, i) =>
        Object.keys(c)
          .filter(k => c[k] !== saved.clips[i]?.[k])
          .map(k => [i, k, c[k], saved.clips[i]?.[k]]),
      )
      .flat(),
  );
  await page.click('#mixbtn');
  await page.locator('.it[data-a="new"]').click();
  await wait(300);
  check('new mix is empty', (await S()).n === 0);
  await page.click('#mixbtn');
  await page.locator('.it[data-id]').first().click();
  await page.waitForFunction(() => mixPlanner.mix.clips.length > 0);
  check('open from the menu', (await S()).n === saved.n);
  await clipButton(1, '[data-mv="1"]');
  check('play later button', (await S()).titles[2] === saved.titles[1]);
  await clipButton(2, '.x');
  check('remove button', (await S()).n === saved.n - 1);
  await analysed();
  await page.click('#zf');
  await wait(1500);
  await page.screenshot({ path: join(shots, '2-mix.png') });
  await ev(() => {
    const a = mixPlanner;
    a.tl.zoom(14);
    a.tl.scroll(a.tl.X(a.mix.clips[1].s + a.mix.clips[1].swap * a.mix.len(a.mix.clips[1])) - 700);
  });
  await wait(300);
  await page.screenshot({ path: join(shots, '3-zoom.png') });
  await page.click('#mixbtn');
  await page.locator('.it.danger').click();
  await page.locator('.it.danger').click();
  await wait(400);
  check('delete asks twice and keeps a copy', (await S()).n === 0 && readdirSync(join(data, 'mixes/deleted')).length === 1);

  // A long set: memory and speed
  await ev(() => {
    const a = mixPlanner;
    let k = 0;
    for (const t of a.lib.values())
      if (t.bpm > 135 && t.bpm < 150 && t.key && t.folder !== 'OldLibrary') {
        a.mix.add(t);
        a.analyse(t);
        if (++k === 20) break;
      }
    a.br.follow();
    a.changed();
    a.tl.fit();
  });
  await analysed();
  const cost = await ev(() => {
    const t = performance.now();
    for (let i = 0; i < 10; i++) mixPlanner.tl.draw();
    return (performance.now() - t) / 10;
  });
  check('20 tracks redraw quickly', cost < 40, cost.toFixed(1) + ' ms');
  await ev(() => mixPlanner.seek(mixPlanner.mix.clips[9].s + 5, true));
  await playing();
  await wait(2500);
  const held = await ev(() => mixPlanner.player.held);
  check('only nearby tracks are held in memory', held <= 4, held);
  await page.keyboard.press(' ');
  check('no errors in the console', errors.length === 0, errors);
} catch (e) {
  fails++;
  console.log('FAIL stopped:', e.message.split('\n').slice(0, 4).join(' | '));
  await page.screenshot({ path: join(shots, 'fail.png') });
  console.log(errors);
}
await browser.close();
server.kill();
rmSync(data, { recursive: true });
console.log(`${n - fails}/${n} passed`);
process.exit(fails ? 1 : 0);
