import test, { beforeEach, afterEach, mock } from 'node:test';
import assert from 'node:assert/strict';
import { Mix } from '../ui/model.js';

// A Web Audio stand-in that records what was scheduled and lets the test move the clock
class Param {
  value = 0;
  curves = [];
  setValueCurveAtTime(values, at, dur) {
    for (const c of this.curves) assert.ok(at >= c.at + c.dur - 1e-9 || at + dur <= c.at + 1e-9, 'curves overlap');
    assert.ok(at >= 0 && dur > 0);
    this.curves.push({ values, at, dur });
  }
  cancelScheduledValues() {
    this.curves = [];
  }
}
class Node {
  gain = new Param();
  frequency = new Param();
  Q = new Param();
  threshold = {};
  knee = {};
  ratio = {};
  attack = {};
  release = {};
  playbackRate = { value: 1 };
  connect(n) {
    return n;
  }
  disconnect() {
    this.gone = true;
  }
  start(...a) {
    this.started = a;
  }
  stop() {
    this.stopped = true;
  }
}
let ctx, sources, fetched, rates;
class Context {
  currentTime = 0;
  destination = new Node();
  constructor() {
    ctx = this;
  }
  resume() {
    return Promise.resolve();
  }
  createBufferSource() {
    const n = new Node();
    sources.push(n);
    return n;
  }
  createBiquadFilter() {
    return new Node();
  }
  createGain() {
    return new Node();
  }
  createDynamicsCompressor() {
    return new Node();
  }
  decodeAudioData(b) {
    return Promise.resolve({ duration: 200, from: b });
  }
}
globalThis.AudioContext = Context;
globalThis.location = { protocol: 'mp:', port: '' };
let broken = false;
globalThis.fetch = url => {
  const q = new URL(url).searchParams;
  fetched.push(q.get('f'));
  rates.push(+q.get('rate'));
  return Promise.resolve(
    broken
      ? { ok: false, status: 400, text: () => Promise.resolve('gone') }
      : { ok: true, arrayBuffer: () => Promise.resolve(new ArrayBuffer(8)) },
  );
};
const { Player, Audition, dB } = await import('../ui/player.js');

const track = (bpm, i) => {
  const b = 60 / bpm;
  return {
    file: `t${i}`,
    title: `T${i}`,
    bpm,
    grid: 0.5,
    len: 200,
    phrases: Array.from({ length: 13 }, (_, k) => 0.5 + k * 32 * b),
    key: '8m',
  };
};
const mixOf = (...bpms) => {
  const m = new Mix();
  bpms.forEach((b, i) => m.add(track(b, i)));
  return m;
};
const settle = async () => {
  for (let i = 0; i < 20; i++) await Promise.resolve();
};
let player, errors;
beforeEach(() => {
  mock.timers.enable({ apis: ['setInterval'] });
  sources = [];
  fetched = [];
  rates = [];
  errors = [];
  broken = false;
  player = new Player({ onState() {}, onError: e => errors.push(e.message) });
});
afterEach(() => {
  player.stop();
  mock.timers.reset();
});
const advance = async s => {
  ctx.currentTime += s;
  mock.timers.tick(500);
  await settle();
};

test('starts in the middle of a track at the right place and speed', async () => {
  const mix = mixOf(150, 146);
  await player.play(mix, 20);
  const [at, offset] = sources[0].started;
  assert.ok(Math.abs(at - player.run.t0) < 1e-9);
  assert.ok(Math.abs(offset - 20.5) < 1e-9);
  ctx.currentTime = player.run.t0 + 3;
  assert.ok(Math.abs(player.pos - 23) < 1e-9);
});
test('the next track is loaded ahead and starts exactly on its place', async () => {
  const mix = mixOf(150, 146, 154);
  await player.play(mix, 0);
  assert.equal(sources.length, 1);
  const start = mix.clips[1].s;
  await advance(start - 30);
  assert.equal(sources.length, 2);
  assert.ok(Math.abs(sources[1].started[0] - (player.run.t0 + start)) < 1e-9);
  const m = mix.clips[1];
  assert.ok(Math.abs(rates[1] - 150 / 146) < 1e-12, 'asked for at the master tempo');
  assert.equal(sources[1].playbackRate.value, 1, 'speeding up here would change the key');
  assert.ok(Math.abs(sources[1].started[1] - (m.inP * 146) / 150) < 1e-9);
  assert.ok(Math.abs(sources[1].started[2] - (m.e - m.s)) < 1e-9);
  assert.deepEqual(fetched, ['t0', 't1'], 'the third track is not loaded yet');
});
test('finished tracks leave the memory', async () => {
  const mix = mixOf(150, 150, 150, 150);
  await player.play(mix, 0);
  await advance(mix.clips[2].s + 40);
  await advance(1);
  assert.ok(player.held <= 2, `${player.held} held`);
});
test('stops by itself at the end of the mix', async () => {
  const mix = mixOf(150);
  await player.play(mix, mix.total - 2);
  await advance(3);
  assert.ok(!player.playing && sources[0].stopped);
});
test('stopping while loading never starts the sound', async () => {
  const p = player.play(mixOf(150), 0);
  player.stop();
  await p;
  await settle();
  assert.equal(sources.length, 0);
  assert.ok(!player.active);
});
test('two quick starts leave one sounding', async () => {
  const mix = mixOf(150);
  await Promise.all([player.play(mix, 0), player.play(mix, 30)]);
  assert.equal(sources.filter(s => !s.stopped).length, 1);
  assert.equal(player.run.from, 30);
});
test('a file that cannot be read is reported and can be tried again', async () => {
  broken = true;
  await player.play(mixOf(150), 0);
  assert.deepEqual(errors, ['gone']);
  assert.ok(!player.active);
  broken = false;
  await player.play(mixOf(150), 0);
  assert.ok(player.playing);
});
test('EQ curves are replaced, not piled up, when the transition changes while playing', async () => {
  const mix = mixOf(150, 150),
    x = mix.clips[1].s + 5;
  await player.play(mix, x);
  ctx.currentTime += 2;
  mix.clips[1].mode = 'Cut';
  player.recurve();
  for (const [j, c] of player.run.ch) {
    c.params.forEach(p => assert.equal(p.curves.length, 1));
    const { values, at } = c.params[3].curves[0],
      g = mix.gains(j, x + at - player.run.t0);
    assert.ok(Math.abs(values[0] - g[3]) < 1e-6);
  }
});
test('tracks made ready beforehand are not loaded again, and another tempo is loaded anew', async () => {
  const mix = mixOf(150, 146);
  player.warm(
    mix,
    mix.clips.map(m => m.t),
  );
  await settle();
  assert.equal(sources.length, 0);
  await player.play(mix, mix.clips[1].s + 1);
  assert.equal(fetched.length, 2);
  assert.equal(sources.length, 2);
  mix.tempo = 148;
  mix.layout();
  await player.play(mix, mix.clips[1].s + 1);
  assert.deepEqual(rates.slice(2), [148 / 150, 148 / 146]);
});
test('silence is really quiet and full is untouched', () => {
  assert.equal(dB(1), 0);
  assert.equal(dB(0), -40);
  assert.ok(dB(0.5) < -15);
});

test('quick listening stops the mix, starts a third in and jumps', async () => {
  const states = [],
    a = new Audition(player, { onState: () => states.push(a.track?.title), onError: e => errors.push(e.message) });
  await player.play(mixOf(150), 0);
  const t = track(140, 9);
  await a.play(t);
  assert.ok(!player.playing && a.playing);
  assert.ok(Math.abs(sources.at(-1).started[1] - 66) < 1e-9);
  const n = fetched.length;
  await a.play(t, 0.5);
  assert.equal(fetched.length, n, 'a jump does not load the file again');
  assert.equal(sources.at(-1).started[1], 100);
  assert.ok(sources.at(-2).stopped);
  a.stop();
  assert.equal(a.track, null);
  assert.equal(states.at(-1), undefined);
});
