/**
 * The app as its scenarios' database has it, served to a browser: what the
 * audit and the likeness both need. Each of them writes this file afresh beside
 * its own program on every run.
 */

import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';

import type { Page } from '@playwright/test';

/** How long the app has to answer first, and a page to be drawn. */
export const PATIENCE = 30_000;

/** The app's binary, which is its server and its commands. */
export const binary = process.env.SCENARIO_BINARY ?? '';

const address = process.env.SCENARIO_ADDRESS ?? '';

/** Where it is served. */
export const origin = `http://${address}`;

// What the server has, each command it is asked beside it has too.
Object.assign(process.env, {
    APP_KEY: `base64:${randomBytes(32).toString('base64')}`,
    APP_URL: origin,
    SERVER_HOST: address.split(':')[0],
    SERVER_PORT: address.split(':')[1],
    MAIL_MAILER: 'log',
    QUEUE_CONNECTION: 'database',
    LOG_LEVEL: 'warn',
});

/** Serves the app while `work` is done. */
export async function served(work: () => Promise<void>): Promise<void> {
    const server = spawn(binary, [], { stdio: ['ignore', 'ignore', 'inherit'] });
    const ended = new Promise<void>((resolve) => server.once('exit', () => resolve()));
    try {
        await answers(() => server.exitCode !== null);
        await work();
    } finally {
        server.kill('SIGTERM');
        await ended;
    }
}

/** Waits until the app answers, unless it `isOver`. */
async function answers(isOver: () => boolean): Promise<void> {
    for (const until = Date.now() + PATIENCE; Date.now() < until; ) {
        if (isOver()) {
            break;
        }
        const answered = await fetch(origin).catch(() => null);
        if (answered) {
            return;
        }
        await new Promise((resolve) => setTimeout(resolve, 100));
    }
    throw new Error(`the app did not answer at ${origin}`);
}

/** Makes a user of the role `role` with `user:create`, and signs them in. */
export async function signIn(page: Page, role: string | null): Promise<void> {
    const email = `reader-${randomBytes(6).toString('hex')}@example.com`;
    const password = randomBytes(12).toString('hex');
    const ran = spawnSync(binary, ['user:create', email, '--name', 'Reader', ...(role === null ? [] : ['--role', role])], {
        input: `${password}\n`,
        encoding: 'utf8',
    });
    if (ran.status !== 0) {
        throw new Error(`user:create failed: ${ran.stdout}${ran.stderr}`);
    }
    await page.goto('/sign-in');
    await page.locator('[name="email"]').fill(email);
    await page.locator('[name="password"]').fill(password);
    await page.locator('[name="password"]').press('Enter');
    await page.waitForURL((url) => url.pathname !== '/sign-in', { timeout: PATIENCE });
    await page.close();
}
