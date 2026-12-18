/**
 * The trial app as the suite runs it: where it is, the address it serves
 * on, and the environment its binary is given, both as the web server and
 * as a console command (`account.ts`).
 */

import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';

/** The repository's root. */
export const repository = path.resolve(__dirname, '../..');

/** The trial app. */
export const trial = path.join(repository, 'trial');

/** The trial's binary, built by whoever runs the suite. */
export const binary = path.join(trial, 'target', 'debug', 'ignibyte-trial');

/** The suite's address: `just trial-serve` keeps 127.0.0.1:8093. */
export const ADDR = '127.0.0.1:8094';

/**
 * The trial's role's URL for `ignibyte_trial_gate`, which the browser lane
 * empties and migrates before each run. The password is the one
 * `bin/trial.sh` generated on this machine (var/db/, ignored).
 */
function gateDatabase(): string {
  const password = readFileSync(path.join(repository, 'var/db/ignibyte_trial.password'), 'utf8').trim();
  return `postgres://ignibyte_trial:${password}@127.0.0.1:5493/ignibyte_trial_gate`;
}

/**
 * The variables the trial's binary runs with, which win over its `.env`.
 * The app key is fresh each run, and set in the runner's own environment too
 * (`??=`), so every worker that loads this file again shares it.
 */
export function environment(): Record<string, string> {
  return {
    APP_KEY: (process.env.IGNIBYTE_SUITE_APP_KEY ??= `base64:${randomBytes(32).toString('base64')}`),
    APP_URL: `http://${ADDR}`,
    SERVER_HOST: ADDR.split(':')[0],
    SERVER_PORT: ADDR.split(':')[1],
    DATABASE_URL: gateDatabase(),
    // The disk the shell gives the scenarios, which `bin/trial.sh gate-db` empties with the database.
    FILESYSTEM_DISK: 'scenarios',
  };
}
