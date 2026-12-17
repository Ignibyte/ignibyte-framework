/**
 * Opens each page `asked.json` names in a browser, light and dark, and writes
 * what it saw to `seen.json`. It judges nothing: `ignibyte audit` does, and
 * writes this file afresh on every run.
 */

import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { AxeBuilder } from '@axe-core/playwright';
import { chromium } from '@playwright/test';
import type { BrowserContext, Page } from '@playwright/test';

interface Value {
    name: string;
    kind: 'text' | 'tick' | 'choice' | 'first';
    value: string;
}

interface Row {
    table: string;
    /** The form that makes one; none when the command does. */
    form: string | null;
    command: string[];
    values: Value[];
    /** The tables it needs a row of first. */
    needs: string[];
    /** The role of the user who makes it; none when any user may. */
    role: string | null;
}

interface Visit {
    page: string;
    path: string;
    signed_in: boolean;
    /** The role of that user; none for a page any user may open. */
    role: string | null;
    /** The table whose row stands in for the parameter. */
    row: string | null;
}

/** WCAG 2.1 A and AA, and nothing turned off. */
const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'];

/** How long the app has to answer first, and a page to be drawn. */
const PATIENCE = 30_000;

const here = import.meta.dirname;
const binary = process.env.SCENARIO_BINARY ?? '';
const address = process.env.SCENARIO_ADDRESS ?? '';
const origin = `http://${address}`;
const asked: { rows: Row[]; visits: Visit[] } = JSON.parse(readFileSync(path.join(here, 'asked.json'), 'utf8'));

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

const server = spawn(binary, [], {
    stdio: ['ignore', 'ignore', 'inherit'],
});
const ended = new Promise<void>((resolve) => server.once('exit', () => resolve()));
try {
    await answers();
    const browser = await chromium.launch();
    try {
        const guest = await browser.newContext({ baseURL: origin });
        const users = new Map<string | null, BrowserContext>();
        // A user of each role is made and signed in when a page first asks for one.
        const as = async (role: string | null): Promise<BrowserContext> => {
            const held = users.get(role);
            if (held) {
                return held;
            }
            const user = await browser.newContext({ baseURL: origin });
            await signIn(await user.newPage(), role);
            users.set(role, user);
            return user;
        };
        const ids = new Map<string, string>();
        const rows = [];
        const unmade = new Set<string>();
        for (const row of asked.rows) {
            // Its form would offer nothing to choose.
            if (row.needs.some((table) => unmade.has(table))) {
                unmade.add(row.table);
                continue;
            }
            const refused = await made(await (await as(row.role)).newPage(), row, ids);
            if (refused.length > 0) {
                unmade.add(row.table);
            }
            rows.push({ table: row.table, refused });
        }
        const visits = [];
        for (const visit of asked.visits) {
            const id = visit.row === null ? '' : ids.get(visit.row);
            if (id === undefined) {
                continue;
            }
            const at = visit.path.replace(/\{[^}]*\}/, id);
            for (const theme of ['light', 'dark'] as const) {
                const page = await (visit.signed_in ? await as(visit.role) : guest).newPage();
                // Picked, as a visitor picks it: an app may begin in one mode whatever the system's is.
                await page.addInitScript((mode) => localStorage.setItem('theme', mode), theme);
                await page.emulateMedia({ colorScheme: theme });
                visits.push({ page: visit.page, path: at, theme, ...(await seen(page, at)) });
                await page.close();
            }
        }
        writeFileSync(path.join(here, 'seen.json'), JSON.stringify({ rows, visits }, null, 2));
    } finally {
        await browser.close();
    }
} finally {
    server.kill('SIGTERM');
    await ended;
}

/** Waits until the app answers. */
async function answers(): Promise<void> {
    for (const until = Date.now() + PATIENCE; Date.now() < until; ) {
        if (server.exitCode !== null) {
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
async function signIn(page: Page, role: string | null): Promise<void> {
    const email = `audit-${randomBytes(6).toString('hex')}@example.com`;
    const password = randomBytes(12).toString('hex');
    const ran = spawnSync(binary, ['user:create', email, '--name', 'Audit', ...(role === null ? [] : ['--role', role])], {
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

/** Makes `row`, and returns why it was refused, a line for each reason. */
async function made(page: Page, row: Row, ids: Map<string, string>): Promise<string[]> {
    if (row.form === null) {
        const ran = spawnSync(binary, row.command, { encoding: 'utf8' });
        const id = ran.status === 0 ? await listed(page, row.table) : undefined;
        if (id !== undefined) {
            ids.set(row.table, id);
        }
        await page.close();
        return ran.status === 0 ? [] : [`\`${row.command.join(' ')}\` failed: ${ran.stdout}${ran.stderr}`.trim()];
    }
    try {
        await page.goto(row.form);
        for (const { name, kind, value } of row.values) {
            const control = page.locator(`#field-${name}`);
            if (kind === 'tick') {
                await control.setChecked(value === 'true');
            } else if (kind === 'choice') {
                await control.selectOption(value);
            } else if (kind === 'first') {
                const first = await control.locator('option:not([value=""])').first().getAttribute('value');
                await control.selectOption(first);
            } else {
                await control.fill(value);
            }
        }
        const answered = page.waitForResponse((response) => response.request().method() === 'POST');
        await page.locator('main button[type="submit"]').click();
        await answered;
        const shown = new RegExp(`^/${row.table}/(\\d+)$`);
        const landed = () => shown.exec(new URL(page.url()).pathname)?.[1];
        await page
            .waitForFunction(
                (source) =>
                    new RegExp(source).test(location.pathname) || document.querySelector('[aria-invalid="true"]') !== null,
                shown.source,
                { timeout: 5_000 },
            )
            .catch(() => undefined);
        const id = landed() ?? (await listed(page, row.table));
        if (id !== undefined) {
            ids.set(row.table, id);
            return [];
        }
        const said = await page.locator('[id^="field-"][id$="-error"]').allInnerTexts();
        return said.length > 0 ? said : [`its form went to ${new URL(page.url()).pathname}, and no row is listed`];
    } catch (error) {
        return [String(error).split('\n')[0] ?? ''];
    } finally {
        await page.close();
    }
}

/** The id of the first row the list of `table` links to, unless a form refused it. */
async function listed(page: Page, table: string): Promise<string | undefined> {
    if ((await page.locator('[aria-invalid="true"]').count()) > 0) {
        return undefined;
    }
    await page.goto(`/${table}`);
    await page.waitForSelector('#app > *', { timeout: 5_000 }).catch(() => undefined);
    const links = await page.locator('a').evaluateAll((all) => all.map((one) => one.getAttribute('href') ?? ''));
    return links.map((link) => new RegExp(`^/${table}/(\\d+)$`).exec(link)?.[1]).find((id) => id !== undefined);
}

/** What the page at `at` is, once it is drawn and still. */
async function seen(page: Page, at: string) {
    const thrown: string[] = [];
    page.on('pageerror', (error) => thrown.push(error.message));
    const answer = await page.goto(at);
    await page.waitForSelector('#app > *', { timeout: 5_000 }).catch(() => thrown.push('it draws nothing'));
    await page.evaluate(async () => {
        await document.fonts.ready;
        await Promise.allSettled(document.getAnimations().map((animation) => animation.finished));
    });
    const found = await page.evaluate(() => ({
        opened: (JSON.parse(document.querySelector('script[data-page]')?.textContent ?? '{}') as { component?: string })
            .component,
        layout: document.querySelector('[data-layout]')?.getAttribute('data-layout') ?? '',
        regions: [...document.querySelectorAll('[data-region]')].map((one) => one.getAttribute('data-region') ?? ''),
    }));
    // A contrast the engine could not measure is a fault too: a check that did not run is not a pass.
    const { violations, incomplete } = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const faults = [...violations, ...incomplete.filter(({ id }) => id === 'color-contrast')];
    return {
        status: answer?.status() ?? 0,
        opened: found.opened ?? null,
        layout: found.layout,
        regions: found.regions,
        thrown,
        violations: faults.flatMap(({ id, help, nodes }) =>
            nodes.map((node) => {
                const data = node.any.map((check) => check.data).find((one) => one?.fgColor !== undefined);
                return {
                    rule: id,
                    help,
                    element: node.target.join(' '),
                    measured: data
                        ? `${data.fgColor} on ${data.bgColor} is ${data.contrastRatio}, and needs ${data.expectedContrastRatio}`
                        : null,
                };
            }),
        ),
    };
}
