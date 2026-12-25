import type { PlayableTrack } from '#domain/Track'
import { KickMeter } from '#e2e/KickMeter'
import { expect, SET, test } from '#e2e/test'

test('playing from anywhere, the preview and FOLLOW', async ({ page, planner }) => {
  await planner.arrange(...SET.slice(0, 3))
  await page.click('#zf')
  const ruler = await planner.box('#ruler')
  await page.mouse.click(ruler.x + 400, ruler.y + 10)
  expect(await planner.state()).toMatchObject({ playing: false })
  await page.waitForTimeout(400)
  await page.mouse.dblclick(ruler.x + 500, ruler.y + 10)
  await planner.playing()
  const from = (await planner.state()).head
  await page.waitForTimeout(1000)
  const later = (await planner.state()).head
  expect(later - from).toBeGreaterThan(0.8)
  expect(later - from).toBeLessThan(1.3)

  const { x, y } = await planner.box(planner.clip(0))
  await page.mouse.click(x + 100, y + 60)
  await planner.playing()
  expect((await planner.state()).head).toBeLessThan(from)
  // A slow press on the ruler: the playhead must not run back to where it was before the button is let go
  await page.mouse.move(ruler.x + 700, ruler.y + 10)
  await page.mouse.down()
  await page.waitForTimeout(400)
  const held = (await planner.state()).head
  expect(held).toBeGreaterThan(from + 10)
  await page.mouse.up()
  await planner.playing()
  const jumped = (await planner.state()).head - held
  expect(jumped).toBeGreaterThanOrEqual(-0.01)
  expect(jumped).toBeLessThan(1)
  await page.keyboard.press(' ')
  expect((await planner.state()).playing).toBe(false)

  await page.click('#hear')
  await planner.playing()
  const inView = () =>
    page.evaluate(() => {
      const { timeline, playback } = mixPlanner
      const at = timeline.xOf(playback.head) - timeline.element.scrollLeft
      return at >= 0 && at <= timeline.element.clientWidth
    })
  const scrolled = () => page.evaluate(() => mixPlanner.timeline.element.scrollLeft)
  await page.evaluate(() => mixPlanner.timeline.zoom(12))
  await page.waitForTimeout(1000)
  expect(await inView()).toBe(true)
  await page.evaluate(() => mixPlanner.playback.seek(mixPlanner.mix.clips[1].start - 20, true))
  await planner.playing()
  await page.waitForTimeout(1500)
  // Runs smoothly: the playhead stays in the middle while the view moves in every frame
  const run = await page.evaluate(async () => {
    const { timeline, playback } = mixPlanner,
      { element } = timeline,
      places: number[] = [],
      views: number[] = [],
      gaps: number[] = []
    let last = performance.now()
    for (let i = 0; i < 90; i++) {
      await new Promise(requestAnimationFrame)
      const now = performance.now()
      gaps.push(now - last)
      last = now
      places.push(timeline.xOf(playback.head) - element.scrollLeft - element.clientWidth / 2)
      views.push(element.scrollLeft)
    }
    gaps.sort((a, b) => a - b)
    const steps = views.slice(1).map((v, i) => v - views[i])
    return { places, steps, scale: timeline.scale, middle: gaps[45], worst: gaps[88] }
  })
  expect(Math.max(...run.places.map(Math.abs)), 'in the middle').toBeLessThan(40)
  expect(Math.min(...run.steps)).toBeGreaterThanOrEqual(0)
  expect(Math.max(...run.steps), 'no jumps').toBeLessThan(40)
  await page.mouse.move(700, 150)
  await page.mouse.wheel(1800, 0)
  await page.waitForTimeout(300)
  const away = await scrolled()
  await page.waitForTimeout(1000)
  expect(await scrolled(), 'not pulled back').toBe(away)
  expect(await planner.state()).toMatchObject({ follow: true, playing: true })
  await expect(page.locator('#follow')).toHaveClass('away')
  await page.click('#follow')
  await page.waitForTimeout(200)
  expect(await inView()).toBe(true)
  await expect(page.locator('#follow')).toHaveClass('on')
  // Playing from another place brings it back as well
  await page.mouse.move(700, 150)
  await page.mouse.wheel(900, 0)
  await expect(page.locator('#follow')).toHaveClass('away')
  await page.mouse.dblclick(ruler.x + 900, ruler.y + 10)
  await expect(page.locator('#follow')).toHaveClass('on')
  await page.click('#follow')
  expect(await planner.state()).toMatchObject({ follow: false, playing: true })
  await page.click('#follow')
  await page.evaluate(() => mixPlanner.timeline.reveal(mixPlanner.mix.clips[1].start))
  await planner.drag(await planner.middle('.lv[data-j="1"][data-level="outLevel"]'), { by: 0, down: 25 })
  expect((await planner.state()).playing, 'changing a volume keeps playing').toBe(true)
  expect((await planner.state()).clips[1].levels.volume.outLevel).toBeLessThan(1)
})

test('the music plays on while the mix is edited', async ({ page, planner }) => {
  await planner.arrange(...SET.slice(0, 3))
  await page.click('#zf')
  const { clips, bar } = await planner.state()
  await page.evaluate(() => mixPlanner.playback.seek(mixPlanner.mix.clips[1].start - 30, true))
  await planner.playing()
  const scale = await planner.scale()
  const heard = () =>
    page.evaluate(() => {
      const { mix, player } = mixPlanner
      return { second: mix.toTrack(mix.clips[0], player.position), at: performance.now() }
    })
  const from = await heard()
  const goesOn = async (what: string) => {
    const now = await heard()
    expect((await planner.state()).playing, what).toBe(true)
    expect(Math.abs(now.second - from.second - (now.at - from.at) / 1000), what).toBeLessThan(0.15)
  }
  const { x, y, width } = await planner.box(planner.clip(1))
  await planner.drag({ x: x + width / 2, y: y + 60 }, { by: 4 * bar * scale })
  expect((await planner.state()).clips[1].start).not.toBe(clips[1].start)
  await goesOn('sliding')
  const edge = await planner.box(planner.clip(0).locator('.tm.r'))
  await planner.drag({ x: edge.x + 6, y: edge.y + 40 }, { by: -4 * bar * scale })
  await goesOn('trimming')
  await page.click('[data-b="16"]')
  await goesOn('the length of a transition')
  await planner.drag(await planner.middle('.lv[data-j="1"][data-level="inFrom"]'), { by: 0, down: -20 })
  await goesOn('a volume')
  await page.keyboard.press('Meta+z')
  await goesOn('undo')
  await planner.pressOnClip(2, '.x')
  await goesOn('removing another track')
})

test('quick listening takes over from the mix and gives it back', async ({ page, planner }) => {
  await planner.arrange(...SET.slice(0, 2))
  await page.keyboard.press(' ')
  await planner.playing()
  await page.locator('#rows .cv').nth(1).click()
  await planner.listening()
  expect((await planner.state()).playing).toBe(false)
  await page.keyboard.press('ArrowDown')
  await page.waitForFunction(() => mixPlanner.browser.current === 2 && mixPlanner.audition.playing)
  await page.keyboard.press(' ')
  await planner.playing()
  expect((await planner.state()).listening).toBe(false)
})

test('master tempo', async ({ page, planner }) => {
  await planner.arrange(...SET.slice(0, 2))
  await planner.setTempo('145')
  expect(await planner.state()).toMatchObject({ bpm: 145, clips: [{}, { overlap: 32 }] })
  await page.click('#bp')
  expect((await planner.state()).bpm).toBe(145.5)
  await planner.setTempo('')
  expect((await planner.state()).bpm).toBeCloseTo(150, 2)

  await page.keyboard.press(' ')
  await planner.playing()
  for (let i = 0; i < 3; i++) await page.click('#bp')
  await planner.playing()
  expect((await planner.state()).bpm).toBeCloseTo(151.5, 2)
})

test('kicks of tracks with other tempos fall on one beat, and a transition made ready starts at once', async ({
  page,
  planner,
}) => {
  await planner.arrange(...SET)
  await page.evaluate(() => {
    const good =
      (bpm: number) => (t: { bpm: number | null; grid: number | null; folder: string; file: string; len: number }) =>
        Math.round(t.bpm ?? 0) === bpm &&
        (t.grid ?? 0) > 0.02 &&
        t.folder !== 'OldLibrary' &&
        t.file.endsWith('.flac') &&
        t.len > 150
    for (const bpm of [146, 154]) {
      const track = mixPlanner.library.tracks.find(good(bpm))
      if (track) mixPlanner.add(track)
    }
  })
  await planner.analysed()
  const { clips } = await planner.state()
  expect(clips).toHaveLength(6)
  const late = await new KickMeter(page).measure()
  expect(Math.max(...late) - Math.min(...late), `ms: ${late}`).toBeLessThanOrEqual(15)

  await page.evaluate(() => mixPlanner.playback.seek(mixPlanner.mix.clips[1].start + 1))
  await page.waitForTimeout(8000)
  const began = Date.now()
  await page.keyboard.press(' ')
  await planner.playing()
  expect(Date.now() - began).toBeLessThan(700)
})

test('kicks stay together while the tempo changes', async ({ page, planner }) => {
  await planner.arrange(...SET.slice(0, 2), 'the sound of e (extended')
  await page.evaluate(() => {
    const { mix } = mixPlanner
    const { start } = mix.clips[1]
    for (const [second, bpm] of [
      [start - 20, 150],
      [start + 25, 139],
      [mix.clips[2].start + 20, 144],
    ]) {
      const point = mix.addTempo(second)
      if (point) mix.setTempo(point, { second: point.second, bpm })
    }
    mixPlanner.changed()
  })
  const late = await new KickMeter(page).measure()
  expect(Math.max(...late) - Math.min(...late), `ms: ${late}`).toBeLessThanOrEqual(12)
  console.log('kicks, ms from the beat:', late)
})

test('a long set: quick to draw, few tracks in memory', async ({ page, planner }) => {
  await page.evaluate(() => {
    const { mix, library } = mixPlanner
    const fits = (t: { bpm: number | null; key: string; folder: string }) =>
      !!t.bpm && t.bpm > 135 && t.bpm < 150 && !!t.key && t.folder !== 'OldLibrary'
    for (const track of library.tracks.filter(fits).slice(0, 20)) {
      mix.add(track as PlayableTrack)
      void mixPlanner.analyse(track)
    }
    mixPlanner.changed()
    mixPlanner.timeline.fit()
  })
  await planner.analysed()
  const cost = await page.evaluate(() => {
    const began = performance.now()
    for (let i = 0; i < 10; i++) mixPlanner.timeline.draw()
    return (performance.now() - began) / 10
  })
  expect(cost).toBeLessThan(40)
  await page.evaluate(() => mixPlanner.playback.seek(mixPlanner.mix.clips[9].start + 5, true))
  await planner.playing()
  await page.waitForTimeout(1500)
  expect(await page.evaluate(() => mixPlanner.sounds.size)).toBeLessThanOrEqual(4)
})

test('the sound card rests after the sound stops and wakes with the next one', async ({ page, planner }) => {
  await page.evaluate(() => {
    const { resume } = AudioContext.prototype
    AudioContext.prototype.resume = function () {
      Object.assign(window, { soundCard: this })
      return resume.call(this)
    }
  })
  await planner.arrange(...SET.slice(0, 2))
  const state = () => page.evaluate(() => (window as unknown as { soundCard: AudioContext }).soundCard.state)
  for (let i = 0; i < 2; i++) {
    await page.keyboard.press(' ')
    await planner.playing()
    expect(await state()).toBe('running')
    await page.keyboard.press(' ')
    await expect.poll(state).toBe('suspended')
  }
})
