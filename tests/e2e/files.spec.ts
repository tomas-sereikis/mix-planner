import { expect, SET, test } from '#e2e/test'

const NAME = 'QA <b>set</b>'

test('naming, saving, opening again, duplicating and deleting', async ({ page, planner, backend }) => {
  await expect(page.locator('#save')).toHaveText('SAVE')
  await planner.arrange(...SET)
  await page.click('#zf')
  await planner.pressOnClip(1, '[data-n="1"]')
  await page.keyboard.press('Meta+s')
  await expect(page.locator('#mixname'), 'a mix without a name asks for one').toBeFocused()
  await page.keyboard.type(NAME)
  await page.keyboard.press('Enter')
  await expect(page.locator('#save')).toHaveText('SAVED ✓')
  await expect(page.locator('#msg')).toHaveText(`Saved as “${NAME}”`)
  expect(backend.files('mixes')).toHaveLength(1)

  const saved = await planner.state()
  await page.reload()
  await page.waitForFunction(() => globalThis.mixPlanner?.mix.clips.length > 0, null, { timeout: 60_000 })
  await planner.analysed()
  const { name, clips, titles } = await planner.state()
  expect({ name, clips, titles }).toEqual({ name: NAME, clips: saved.clips, titles: saved.titles })
  await expect(page.locator('#mixname')).toHaveValue(NAME)

  await page.click('#mixbtn')
  await page.locator('.it[data-a="new"]').click()
  await expect(page.locator('#blank')).toBeVisible()
  await expect(page.locator('#mixname')).toHaveValue('')
  await page.click('#mixbtn')
  await page.locator('.it[data-id]').first().click()
  await expect(page.locator('.clip')).toHaveCount(4)
  await planner.analysed()
  await page.screenshot({ path: 'test-results/mix.png' })

  await page.click('#mixbtn')
  await page.locator('.it[data-a="copy"]').click()
  await expect(page.locator('#mixname')).toHaveValue(`${NAME} copy`)
  expect(backend.files('mixes')).toHaveLength(2)

  await page.click('#mixbtn')
  await page.locator('.it.danger').click()
  await page.locator('.it.danger', { hasText: 'Click again' }).click()
  await expect(page.locator('#blank')).toBeVisible()
  expect(backend.files('mixes')).toHaveLength(1)
  expect(backend.files('mixes/deleted')).toHaveLength(1)
})
