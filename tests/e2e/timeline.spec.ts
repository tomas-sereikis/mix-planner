import { expect, SET, test } from '#e2e/test'

test.beforeEach(async ({ page, planner }) => {
  await planner.arrange(...SET)
  await page.click('#zf')
})

test('sliding, the bass swap and the transition buttons', async ({ page, planner }) => {
  await page.evaluate(() => {
    mixPlanner.timeline.zoom(2)
    mixPlanner.timeline.reveal(mixPlanner.mix.clips[1].start)
  })
  const { clips, bar } = await planner.state()
  const scale = await planner.scale()
  const { x, y } = await planner.box(planner.clip(1))
  const grip = { x: x + 200, y: y + 60 }
  await planner.drag(grip, { by: bar * scale + 2 })
  let now = await planner.state()
  expect(now.clips[1].start - clips[1].start).toBeCloseTo(bar, 6)
  expect(now.clips[1].off).toBe(4)
  await planner.drag(grip, { by: 6 * bar * scale, keys: 'Shift' })
  now = await planner.state()
  expect(now.clips[1].start - clips[1].start).toBeCloseTo(8 * bar, 6)
  expect(now.clips[1].off).toBe(0)
  await page.keyboard.press('Meta+z')
  await page.keyboard.press('Meta+z')
  expect((await planner.state()).clips).toEqual(clips)

  await planner.drag(await planner.middle('.sw[data-j="1"] i'), { by: bar * scale })
  now = await planner.state()
  expect((now.clips[1].swap - clips[1].swap) * clips[1].overlap).toBeCloseTo(1, 6)

  await page.evaluate(() => {
    mixPlanner.select(1)
    mixPlanner.timeline.draw()
  })
  await page.click('[data-b="16"]')
  expect((await planner.state()).clips[1].overlap).toBe(16)
})

test('cutting at the edges and at the playhead', async ({ page, planner }) => {
  await page.evaluate(() => {
    mixPlanner.timeline.zoom(2)
    mixPlanner.timeline.reveal(mixPlanner.mix.clips[1].start)
  })
  const { clips, bar } = await planner.state()
  const by = 16 * bar * (await planner.scale())
  const edge = planner.clip(1).locator('.tm.l')
  const taken = await planner.box(edge)
  await page.mouse.move(taken.x + 4, taken.y + 40)
  await page.mouse.down()
  await page.mouse.move(taken.x + 4 + by, taken.y + 40, { steps: 5 })
  const held = await planner.box(edge)
  expect(Math.abs(held.x - taken.x - by), 'the edge follows the pointer').toBeLessThan(3)
  await page.mouse.up()
  expect(Math.abs((await planner.box(edge)).x - held.x), 'and stays there').toBeLessThan(3)
  await page.keyboard.press('Meta+z')
  const end = await planner.box(planner.clip(0).locator('.tm.r'))
  await planner.drag({ x: end.x + 6, y: end.y + 40 }, { by: -8 * bar * (await planner.scale()) })
  const shorter = await planner.state()
  expect(shorter.clips[0].end).toBeCloseTo(clips[0].end - 8 * bar, 6)
  expect(shorter.clips[1].start, 'the next track stays where it was').toBeCloseTo(clips[1].start, 6)
  await page.keyboard.press('Meta+z')
  expect((await planner.state()).clips).toEqual(clips)

  await planner.headInto(1, 0.4)
  await page.keyboard.press('i')
  let now = await planner.state()
  expect(now.clips[1].in).toBeGreaterThan(clips[1].in + 30)
  expect(now.head).toBeCloseTo(now.clips[1].start, 2)
  await planner.headInto(1, 0.7)
  await page.click('#cutr')
  now = await planner.state()
  expect(now.clips[1].out).toBeLessThan(clips[1].out - 20)
  expect(now.clips.map((c) => c.off)).toEqual([0, 0, 0, 0])
  expect(now.clips[2].start, 'never three tracks at once').toBeGreaterThanOrEqual(now.clips[0].end - 1e-6)
  expect(now.clips[2].overlap).toBeGreaterThan(0)
  await page.keyboard.press('Meta+z')
  await page.keyboard.press('Meta+z')
  expect((await planner.state()).clips).toEqual(clips)
})

test('a track cut at its start can be moved far over the one before it', async ({ page, planner }) => {
  await planner.headInto(1, 0.6)
  await page.keyboard.press('i')
  await page.click('#zf')
  const { clips } = await planner.state()
  const scale = await planner.scale()
  await page.evaluate(() => mixPlanner.timeline.scrollTo(0))
  const { x, y, width } = await planner.box(planner.clip(1))
  const away = clips[1].start - 20
  await planner.drag({ x: x + width / 2, y: y + 60 }, { by: -away * scale })
  const now = await planner.state()
  expect(Math.abs(now.clips[1].start - 20)).toBeLessThan(2)
  expect(now.clips[0].out, 'the first track makes room').toBeLessThan(clips[0].out)
  expect(now.clips[0].end).toBeLessThanOrEqual(now.clips[1].end + 1e-6)
  await page.keyboard.press('Meta+z')
  expect((await planner.state()).clips).toEqual(clips)
})

test('volumes at the drop are dragged up and down', async ({ page, planner }) => {
  await page.evaluate(() => {
    mixPlanner.timeline.setHeight(420)
    mixPlanner.timeline.zoom(3)
    mixPlanner.timeline.reveal(mixPlanner.mix.clips[1].start)
  })
  const handle = (name: string) => page.locator(`.lv[data-j="1"][data-level="${name}"]`)
  const { clips } = await planner.state()
  const height = Number(await handle('inLevel').getAttribute('data-lane')) - 27
  await planner.drag(await planner.middle(handle('inLevel')), { by: 0, down: 0.2 * height })
  await planner.drag(await planner.middle(handle('outLevel')), { by: 30, down: 0.6 * height })
  await planner.drag(await planner.middle(handle('outTo')), { by: 0, down: -0.2 * height })
  await expect(handle('outTo')).toHaveText('20%')
  expect((await planner.state()).clips[1].levels.volume.outTo).toBeCloseTo(0.2, 6)
  await planner.drag(await planner.middle(handle('inFrom')), { by: 0, down: -0.3 * height })
  const now = await planner.state()
  expect(now.clips[1].levels.volume.inFrom).toBeCloseTo(0.3, 6)
  await expect(handle('inFrom')).toHaveText('30%')
  expect(now.clips[1].levels.volume.inLevel).toBeCloseTo(0.8, 6)
  expect(now.clips[1].levels.volume.outLevel).toBeCloseTo(0.4, 6)
  expect(now.clips[1].start).toBe(clips[1].start)
  await expect(handle('inLevel')).toHaveText('80%')
  await expect(handle('outLevel')).toHaveText('40%')
  await page.screenshot({ path: 'test-results/volumes.png' })
  await page.click('[data-band="high"]')
  await expect(handle('inFrom')).toHaveText('100%')
  await planner.drag(await planner.middle(handle('inFrom')), { by: 0, down: 0.5 * height })
  const { high, volume } = (await planner.state()).clips[1].levels
  expect(high.inFrom).toBeCloseTo(0.5, 6)
  expect(volume.inFrom, 'the volume is left alone').toBeCloseTo(0.3, 6)
  await page.screenshot({ path: 'test-results/high.png' })
  await page.click('[data-band="low"]')
  await expect(handle('inLevel')).toHaveText('0%')
  await page.click('[data-band="volume"]')
  await handle('inLevel').dblclick()
  expect((await planner.state()).clips[1].levels.volume.inLevel).toBe(1)
  for (let i = 0; i < 6; i++) await page.keyboard.press('Meta+z')
  expect((await planner.state()).clips).toEqual(clips)
})

test('MIX IN and MIX OUT stand on both sides of a transition', async ({ page, planner }) => {
  await page.evaluate(() => mixPlanner.timeline.zoom(2))
  const { clips } = await planner.state()
  const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`
  const transition = page.locator('.ov[data-j="1"]')
  await expect(transition.locator('.tm-in')).toHaveText(`MIX IN ${clock(clips[1].start)}`)
  await expect(transition.locator('.tm-out')).toHaveText(`MIX OUT ${clock(clips[0].end)}`)
  const [box, into, out] = [
    await planner.box(transition),
    await planner.box(transition.locator('.tm-in')),
    await planner.box(transition.locator('.tm-out')),
  ]
  expect(into.x + into.width).toBeLessThanOrEqual(box.x)
  expect(out.x).toBeGreaterThanOrEqual(box.x + box.width)
  await page.screenshot({ path: 'test-results/transition.png' })
})

test('the tempo changes along the mix: points are added, dragged and removed', async ({ page, planner }) => {
  await page.click('[data-band="tempo"]')
  const { clips } = await planner.state()
  const tempos = () =>
    page.evaluate(() => mixPlanner.mix.tempoPoints.map(({ second, point }) => ({ second, bpm: point.bpm })))
  const line = await planner.box('#tempo')
  const press = async (share: number) => {
    const y = await page.locator('.tp').last().boundingBox()
    await page.mouse.click(line.x + share, (y?.y ?? 0) + 8)
  }
  await press(300)
  await press(700)
  expect((await tempos()).map((t) => t.bpm)).toEqual([150, 150])
  const second = page.locator('.tp[data-point="1"]')
  await planner.drag(await planner.middle(second), { by: 0, down: 40 })
  const [first, dragged] = await tempos()
  expect(first.bpm).toBe(150)
  expect(dragged.bpm).toBeLessThan(145)
  await expect(second).toHaveText(dragged.bpm.toFixed(1))
  // Nothing moved in beats, but it takes longer
  expect((await planner.state()).clips).toEqual(clips)
  expect(
    await page.evaluate(() => mixPlanner.mix.toClock(mixPlanner.mix.total) - mixPlanner.mix.total)
  ).toBeGreaterThan(5)
  await page.evaluate((s) => mixPlanner.playback.seek(s), dragged.second)
  await page.screenshot({ path: 'test-results/tempo.png' })
  await expect(page.locator('#mbpm'), 'the tempo at the playhead').toHaveValue(dragged.bpm.toFixed(1))
  await expect(page.locator('#bp')).toBeDisabled()
  await page.evaluate(() => mixPlanner.playback.seek(5))
  await expect(page.locator('#mbpm')).toHaveValue('150.0')
  await planner.drag(await planner.middle('.tp.first'), { by: 20, down: 30 })
  expect((await tempos())[0].second).toBe(0)
  const start = Number(await page.locator('.tp.first').textContent())
  expect(start).toBeLessThan(147)
  await page.evaluate(() => mixPlanner.playback.seek(0))
  await expect(page.locator('#mbpm')).toHaveValue(start.toFixed(1))
  await page.locator('.tp[data-point="2"]').dblclick()
  expect(await tempos()).toHaveLength(2)
  for (let i = 0; i < 5; i++) await page.keyboard.press('Meta+z')
  expect(await tempos()).toHaveLength(0)
  await expect(page.locator('#bp')).toBeEnabled()
  await page.mouse.click(...((p) => [p.x, p.y] as const)(await planner.middle('.tp.first')))
  expect(await tempos(), 'touching the start adds nothing').toHaveLength(0)
})

test('buttons on a clip', async ({ page, planner }) => {
  const { titles, clips, bar } = await planner.state()
  await planner.pressOnClip(1, '[data-n="1"]')
  const moved = (await planner.state()).clips[1].in - clips[1].in
  expect(Math.abs(((moved / bar) % 8) - 1)).toBeLessThan(0.05)
  await page.click('#undo')
  expect((await planner.state()).clips, 'the grid is undone too').toEqual(clips)
  await page.click('#redo')
  expect((await planner.state()).clips[1].in - clips[1].in).toBeCloseTo(moved, 6)
  await planner.pressOnClip(1, '[data-mv="1"]')
  expect((await planner.state()).titles[2]).toBe(titles[1])
  await planner.pressOnClip(2, '.x')
  expect((await planner.state()).titles).not.toContain(titles[1])
})

for (const kind of ['gesture', 'wheel'] as const)
  test(`${kind} zoom is smooth and stays in place`, async ({ page }) => {
    const zoom = await page.evaluate(async (how) => {
      const { timeline } = mixPlanner
      const clip = document.querySelector('.clip[data-j="2"]') as HTMLElement
      const clientX = clip.getBoundingClientRect().left + 60
      const frame = () => new Promise((done) => requestAnimationFrame(done))
      const fire = (type: string, more: object): boolean => {
        const event = Object.assign(new Event(type, { bubbles: true, cancelable: true }), { clientX, ...more })
        clip.dispatchEvent(event)
        return event.defaultPrevented
      }
      const [second, scale] = [timeline.secondAt(clientX), timeline.scale]
      const result = { grew: 0, off: 0, slowest: 0, handled: true, kept: true }
      if (how === 'gesture') result.handled = fire('gesturestart', { scale: 1 })
      for (let i = 1; i <= 40; i++) {
        const handled =
          how === 'gesture'
            ? fire('gesturechange', { scale: 1 + i / 10 })
            : fire('wheel', { ctrlKey: true, deltaY: -6 })
        result.handled &&= handled
        await frame()
        result.off = Math.max(result.off, Math.abs(timeline.secondAt(clientX) - second) * timeline.scale)
        const began = performance.now()
        timeline.place()
        timeline.repaint()
        result.slowest = Math.max(result.slowest, performance.now() - began)
      }
      if (how === 'gesture') fire('gestureend', { scale: 5 })
      await frame()
      // The engine loses a gesture whose element is replaced
      return { ...result, grew: timeline.scale / scale, kept: clip.isConnected }
    }, kind)
    expect(zoom).toMatchObject({ handled: true, kept: true })
    expect(zoom.grew).toBeGreaterThan(5)
    expect(zoom.off).toBeLessThan(1.5)
    expect(zoom.slowest).toBeLessThan(16)
  })

test('the top bar fits with two tracks playing', async ({ page, planner }) => {
  await planner.headInto(1, 0.1)
  await expect(page.locator('.pp')).toHaveCount(2)
  for (const width of [1890, 1870, 1750, 1730, 1512, 1496, 1480, 1300, 1280, 1180]) {
    await page.setViewportSize({ width, height: 900 })
    const over = await page.locator('#bar').evaluate((bar) => bar.scrollWidth - bar.clientWidth)
    expect.soft(over, `${width} px`).toBeLessThanOrEqual(0)
    await page.screenshot({ path: `test-results/bar-${width}.png` })
  }
})
