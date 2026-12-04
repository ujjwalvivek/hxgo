import { defineConfig, devices } from '@playwright/test'

// hxgo keeps ONE process-global editor (PROTOCOL.md §1), so tests share state:
// everything runs serially in a single worker. Each test opens its own fresh file to stay isolated.
const phone = (name: keyof typeof devices) => ({
  ...devices[name],
  // Playwright's iPhone descriptors already set isMobile + hasTouch + WebKit; be explicit anyway.
  hasTouch: true,
  isMobile: true,
  // Real runs use WebKit (what iOS Safari is). Where WebKit can't be installed, HXGO_E2E_BROWSER=chromium
  // runs the same phone sizes in Chromium; HXGO_E2E_BROWSER_PATH points at a browser binary to use.
  ...(process.env.HXGO_E2E_BROWSER ? { browserName: process.env.HXGO_E2E_BROWSER as 'chromium' | 'webkit' } : {}),
  ...(process.env.HXGO_E2E_BROWSER_PATH ? { launchOptions: { executablePath: process.env.HXGO_E2E_BROWSER_PATH } } : {}),
})

export default defineConfig({
  testDir: '.',
  globalSetup: './lib/global-setup.ts',
  workers: 1,
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: 0,
  timeout: 30_000,
  expect: { timeout: 5_000 },
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    video: 'off',
  },
  projects: [
    { name: 'protocol', testMatch: 'protocol/**/*.spec.ts' },
    { name: 'iphone-se', testMatch: 'ui/**/*.spec.ts', use: phone('iPhone SE (3rd gen)') },
    { name: 'iphone-15', testMatch: 'ui/**/*.spec.ts', use: phone('iPhone 15') },
    { name: 'iphone-15-pro-max', testMatch: 'ui/**/*.spec.ts', use: phone('iPhone 15 Pro Max') },
  ],
})
