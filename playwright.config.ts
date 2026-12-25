import { defineConfig } from '@playwright/test'

/** Drives the real UI in WebKit, the engine the app uses, against the real music library */
export default defineConfig({
  testDir: 'tests/e2e',
  outputDir: 'test-results',
  timeout: 45_000,
  fullyParallel: false,
  // Each worker has its own backend, and decoding takes a lot of memory
  workers: 3,
  reporter: 'list',
  use: {
    actionTimeout: 10_000,
    browserName: 'webkit',
    viewport: { width: 1512, height: 900 },
    screenshot: 'only-on-failure',
  },
})
