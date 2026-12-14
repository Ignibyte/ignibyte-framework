import { defineConfig, devices } from '@playwright/test';
import { ADDR, binary, environment, trial } from './trial';

/**
 * The browser lane (CONSTITUTION §0 and §7), adapted from rustal-nextgen's.
 *
 * - One project, `functional`, on the Chromium that @playwright/test pins.
 *   Nothing connects to a remote browser.
 * - The trial app is built by whoever runs the suite (`bin/gate.sh`'s
 *   browser lane: `bin/trial.sh build`, then `bin/trial.sh gate-db`); the
 *   `webServer` below starts that binary and never runs cargo.
 * - Every spec imports `test` from `./guard`, which fails it on a CSP
 *   violation, a console error, an uncaught page error, or a document
 *   without a strict content security policy.
 */

export default defineConfig({
  timeout: 30_000,
  expect: { timeout: 5_000 },
  fullyParallel: false,
  forbidOnly: true,
  retries: 0,
  workers: 1,
  reporter: [['list']],
  use: {
    baseURL: `http://${ADDR}`,
    screenshot: 'only-on-failure',
    trace: 'off',
  },
  webServer: {
    command: `"${binary}"`,
    // The app reads `.env`, `public/build` and `resources/views` from where
    // it runs; the suite's variables win over `.env`.
    cwd: trial,
    env: environment(),
    url: `http://${ADDR}/up`,
    // A server already answering on the port is refused, never tested.
    reuseExistingServer: false,
    // The app drains on SIGTERM.
    gracefulShutdown: { signal: 'SIGTERM', timeout: 5_000 },
    stdout: 'pipe',
    stderr: 'pipe',
    timeout: 30_000,
  },
  projects: [
    {
      name: 'functional',
      testDir: './functional',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
});
