import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { defineConfig, devices } from '@playwright/test';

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

const repository = path.resolve(__dirname, '../..');
const trial = path.join(repository, 'trial');

/** The suite's address: `just trial-serve` keeps 127.0.0.1:8093. */
const ADDR = '127.0.0.1:8094';

/**
 * The trial's role's URL for `ignibyte_trial_gate`, which the browser lane
 * empties and migrates before each run. The password is the one
 * `bin/trial.sh` generated on this machine (var/db/, ignored).
 */
function gateDatabase(): string {
  const password = readFileSync(path.join(repository, 'var/db/ignibyte_trial.password'), 'utf8').trim();
  return `postgres://ignibyte_trial:${password}@127.0.0.1:5493/ignibyte_trial_gate`;
}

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
    command: `"${path.join(trial, 'target', 'debug', 'ignibyte-trial')}"`,
    // The app reads `.env`, `public/build` and `resources/views` from where
    // it runs; the variables below win over `.env`.
    cwd: trial,
    // A fresh app key each run, set in the runner's own environment too
    // (`??=`), so every worker that loads this file again shares it.
    env: {
      APP_KEY: (process.env.IGNIBYTE_SUITE_APP_KEY ??= `base64:${randomBytes(32).toString('base64')}`),
      APP_URL: `http://${ADDR}`,
      SERVER_HOST: ADDR.split(':')[0],
      SERVER_PORT: ADDR.split(':')[1],
      DATABASE_URL: gateDatabase(),
    },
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
