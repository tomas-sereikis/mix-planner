import { expect, test } from '#e2e/test'

test('search, quick listening and Enter', async ({ page, planner }) => {
  expect(await page.evaluate(() => mixPlanner.library.size)).toBeGreaterThan(1000)
  await expect(page.locator('#blank')).toBeVisible()
  await page.fill('#q', 'rave angel')
  await expect(page.locator('#rows .t1').first()).toContainText('Rave Angel')

  await page.locator('#rows .cv').first().click()
  await planner.listening()
  await page.waitForTimeout(500)
  expect(await page.evaluate(() => mixPlanner.audition.position)).toBeGreaterThan(10)
  expect((await planner.state()).clips).toHaveLength(0)

  const strip = await planner.box('.seek')
  await page.mouse.click(strip.x + strip.width * 0.7, strip.y + 5)
  await page.waitForTimeout(500)
  const place = await page.evaluate(() => mixPlanner.audition.position / mixPlanner.audition.length)
  expect(place).toBeGreaterThan(0.68)
  expect(place).toBeLessThan(0.75)
  await page.keyboard.press('p')
  expect((await planner.state()).listening).toBe(false)

  await page.keyboard.press('Enter')
  await planner.analysed()
  expect((await planner.state()).clips).toHaveLength(1)
})

test('filter lists', async ({ page, planner }) => {
  await planner.search('')
  await page.click('[data-for="st"].dd')
  await page.locator('.pop .it', { hasText: 'Techno_Peak' }).click()
  await expect(page.locator('.pop')).toHaveCount(0)
  const folders = await page.locator('#rows .rw > div:last-child').allTextContents()
  expect(folders.length).toBeGreaterThan(0)
  expect(new Set(folders)).toEqual(new Set(['Techno_Peak']))
  await page.click('[data-for="yr"].dd')
  await expect(page.locator('.pop')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.locator('.pop')).toHaveCount(0)
})

test('dragging from the list, undo and redo', async ({ page, planner }) => {
  const timeline = { x: 1400, y: 150 }
  await planner.arrange('rave angel')
  expect(await planner.dragFromList('nifra madness', timeline)).toBe(true)
  await planner.dragFromList('rave till my grave', timeline)
  await planner.analysed()
  await page.click('#zf')
  expect((await planner.state()).titles[2]).toContain('Grave')

  const { x } = await planner.box(planner.clip(1))
  await planner.dragFromList('i feel u feel', { x: x + 40, y: 150 })
  await planner.analysed()
  const { titles, clips } = await planner.state()
  expect(titles).toHaveLength(4)
  expect(titles[1]).toContain('Feel')
  expect(clips.map((c) => c.off)).toEqual([0, 0, 0, 0])

  await planner.dragFromList('obey the code', { x: 700, y: 700 })
  expect((await planner.state()).titles).toEqual(titles)
  await page.keyboard.press('Meta+z')
  expect((await planner.state()).clips).toHaveLength(3)
  await page.keyboard.press('Meta+Shift+z')
  expect((await planner.state()).titles).toEqual(titles)
})
