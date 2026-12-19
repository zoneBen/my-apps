import { defineConfig } from '@playwright/test'

const port = Number(process.env.APP_HUB_E2E_PORT ?? 18090)
const baseURL = `http://127.0.0.1:${port}`
const channel = process.env.PW_CHANNEL

export default defineConfig({
  testDir: './e2e',
  timeout: 90_000,
  expect: { timeout: 10_000 },
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: {
    baseURL,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    ...(channel ? { channel } : {}),
  },
  webServer: {
    command: 'node e2e/run-server.mjs',
    url: `${baseURL}/healthz`,
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
})
