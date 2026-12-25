import { test as base, expect } from '@playwright/test'
import { Backend } from '#e2e/Backend'
import { Planner } from '#e2e/Planner'

/** Every test gets the window open on its own empty data folder, and fails on any error in the console */
export const test = base.extend<{ backend: Backend; planner: Planner }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the fixtures from the pattern
  backend: async ({}, use, { parallelIndex }) => {
    const backend = new Backend(8790 + parallelIndex)
    await backend.ready()
    await use(backend)
    await backend.stop()
  },
  planner: async ({ page, backend }, use) => {
    const planner = new Planner(page)
    await planner.open(backend.url)
    await use(planner)
    expect(planner.errors).toEqual([])
  },
})
export { expect }

/** Four tracks that are in the library, all with a Traktor grid */
export const SET = ['rave angel', 'i feel u feel', 'nifra - madness', 'rave till my grave']
