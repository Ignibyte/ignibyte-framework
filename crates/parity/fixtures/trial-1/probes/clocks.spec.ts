// The probe `clocks`: which time and zone each reader of a round has. It is no case of the
// trial's. The round compares what it prints with the host's clock and the rows.

import { createConnection } from 'node:net';
import { performance } from 'node:perf_hooks';

import { expect } from '@playwright/test';

import { createUser, run, signIn } from './app';
import { travel, travelBack } from './clock';
import { test } from './guard';
import { createNote } from './pages';

/** What the server's clock answers to `word`, which moves nothing. */
async function ask(word: string): Promise<string> {
    return new Promise((resolve, reject) => {
        const socket = createConnection({ path: process.env.SCENARIO_CLOCK ?? '' });
        let said = '';
        socket.setEncoding('utf8');
        socket.on('data', (part: string) => {
            said += part;
        });
        socket.on('error', reject);
        socket.on('end', () => resolve(said.trim()));
        socket.write(`${word}\n`);
    });
}

/** The host's time in milliseconds, by the clock of node that no script moves. */
function host(): number {
    return Math.round(performance.timeOrigin + performance.now());
}

/** What `act` gives, and the host's time just before it and just after it. */
async function timed<Given>(act: () => Promise<Given>): Promise<{ at: [number, number]; is: Given }> {
    const from = host();
    const is = await act();
    return { at: [from, host()], is };
}

/** The time and the zones a command of the app's says it has. */
function command(): { now: string; zone: string } {
    const ran = run(['parity:about']);
    expect(ran.status, 'the command answers').toBe(0);
    const line = ran.output.split('\n').find((one) => one.startsWith('{'));
    return JSON.parse(line ?? '{}');
}

test('clocks', async ({ page, context }) => {
    const elsewhere: string[] = [];
    await context.route('**/*', async (route) => {
        if (new URL(route.request().url()).host === process.env.SCENARIO_ADDRESS) {
            await route.continue();
        } else {
            elsewhere.push('one');
            await route.abort();
        }
    });
    const user = await timed(async () => createUser('Probe'));
    await signIn(page, user.is);
    const first = await timed(async () => createNote(page, { title: 'Parity first', body: 'The first of two.' }));
    const second = await timed(async () => createNote(page, { title: 'Parity second', body: 'The second of two.' }));
    await page.goto('/account');
    await expect(page).toHaveURL(/\/account$/);
    const noon = Date.UTC(2026, 9, 24, 12);
    const browser = await timed(async () =>
        page.evaluate(
            (moment) => ({
                now: Date.now(),
                zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
                hour: new Date(moment).getHours(),
            }),
            noon,
        ),
    );
    const node = await timed(async () => ({
        now: Date.now(),
        made: new Date().getTime(),
        zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
        hour: new Date(noon).getHours(),
    }));
    const zone = await ask('zone');
    const before = { server: await timed(async () => ask('now')), command: await timed(async () => command()) };
    const journey = await timed(async () => travel(120));
    const moved = { server: await timed(async () => ask('now')), command: await timed(async () => command()) };
    await page.waitForTimeout(1_000);
    const later = await timed(async () => ask('now'));
    await travelBack();
    const back = await timed(async () => ask('now'));
    await page.waitForTimeout(1_000);
    const runs = await timed(async () => ask('now'));
    const made = [user.at, first.at, second.at];
    const found = { made, node, browser, zone, before, travel: journey.at, moved, later, back, runs };
    console.log(`PARITY ${JSON.stringify({ ...found, elsewhere: elsewhere.length })}`);
});
