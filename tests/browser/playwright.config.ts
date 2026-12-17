import { defineConfig, devices } from '@playwright/test';
import { ADDR, binary, environment, trial } from './trial';

/**
 * The browser lane (CONSTITUTION §0 and §7), adapted from rustal-nextgen's.
 *
 * - Three projects on the Chromium that @playwright/test pins: `functional`,
 *   `visual` (each page kind and each component against its baseline) and
 *   `audit` (each page kind under axe, WCAG 2.1 A and AA). Nothing connects to
 *   a remote browser.
 * - The trial app is built by whoever runs the suite (`bin/gate.sh`'s
 *   browser lane: `bin/trial.sh build`, then `bin/trial.sh gate-db`); the
 *   `webServer` below starts that binary and never runs cargo.
 * - Every spec imports `test` from `./guard`, which fails it on a CSP
 *   violation, a console error, an uncaught page error, or a document
 *   without a strict content security policy.
 */

export default defineConfig({
  timeout: 30_000,
  expect: {
    timeout: 5_000,
    // Animations stopped, no caret and CSS pixels, so the same page renders
    // the same image every run. The per-pixel color threshold is 0, not
    // Playwright's 0.2, which reads a light border on white as no change.
    // There is no pixel budget either: content that changes from run to run
    // is masked.
    toHaveScreenshot: { animations: 'disabled', caret: 'hide', scale: 'css', threshold: 0 },
  },
  // A run never writes a baseline, a missing one included, so a gate cannot
  // approve whatever it rendered. `just visual-update` passes
  // --update-snapshots=changed and is the only writer.
  updateSnapshots: 'none',
  // Baselines sit beside their specs with no platform or project suffix,
  // because one renderer draws them all (CONSTITUTION §7).
  snapshotPathTemplate: '{testDir}/__screenshots__/{testFilePath}/{arg}{ext}',
  fullyParallel: false,
  forbidOnly: true,
  retries: 0,
  workers: 1,
  reporter: [['list']],
  use: {
    baseURL: `http://${ADDR}`,
    // Not UTC, the server's: a moment shown or posted without its conversion
    // then differs from the one a spec typed.
    timezoneId: 'America/Chicago',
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
    {
      name: 'visual',
      testDir: './visual',
      // A region replaced in place is painted over the old one, and at a round
      // corner that is a shade off one painted anew, in some runs and not in others.
      use: { ...devices['Desktop Chrome'], launchOptions: { args: ['--disable-partial-raster'] } },
    },
    {
      name: 'audit',
      testDir: './audit',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
});
