/**
 * Opens each page `asked.json` names in a browser, light and dark, and writes
 * what it saw to `seen.json`. It judges nothing: `ignibyte audit` does, and
 * writes this file afresh on every run.
 */

import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { AxeBuilder } from '@axe-core/playwright';
import { chromium } from '@playwright/test';
import type { BrowserContext, Page, Response } from '@playwright/test';

import { binary, origin, served, signIn } from './app.ts';

interface Value {
    name: string;
    kind: 'text' | 'tick' | 'choice' | 'first' | 'found';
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
    /** The fields whose value its page shows, which a page's parameter is. */
    keys: string[];
}

interface Visit {
    page: string;
    path: string;
    signed_in: boolean;
    /** The role of that user; none for a page any user may open. */
    role: string | null;
    /** The table whose row stands in for the parameter. */
    row: string | null;
    /** The field of that row the parameter is; its id when none. */
    key: string | null;
    /** Whether it is opened by the last link to it that a mail held. */
    mailed: boolean;
}

/** WCAG 2.1 A and AA, and nothing turned off. */
const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'];

const here = import.meta.dirname;
const asked: { rows: Row[]; visits: Visit[] } = JSON.parse(readFileSync(path.join(here, 'asked.json'), 'utf8'));

await served(async () => {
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
            const id = visit.row === null ? '' : ids.get(visit.key === null ? visit.row : `${visit.row}.${visit.key}`);
            if (id === undefined) {
                continue;
            }
            const at = visit.mailed ? mailed(visit.path) : visit.path.replace(/\{[^}]*\}/, id);
            if (at === undefined) {
                continue;
            }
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
});

/**
 * Opens `at` in `page`, once more when the host's network broke the first load: a
 * container joined or left a bridge, and Chromium failed the load in flight with
 * `net::ERR_NETWORK_CHANGED`, even to the loopback. A second failure, or any other, is
 * thrown as it was.
 */
async function visit(page: Page, at: string): Promise<Response | null> {
    try {
        return await page.goto(at);
    } catch (error) {
        if (!String(error).includes('net::ERR_NETWORK_CHANGED')) {
            throw error;
        }
        return page.goto(at);
    }
}

/** Makes `row`, and returns why it was refused, a line for each reason. */
async function made(page: Page, row: Row, ids: Map<string, string>): Promise<string[]> {
    if (row.form === null) {
        const ran = spawnSync(binary, row.command, { encoding: 'utf8' });
        if (ran.status !== 0) {
            await page.close();
            return [`\`${row.command.join(' ')}\` failed: ${ran.stdout}${ran.stderr}`.trim()];
        }
        // The list's first row, or the row the command says it made, by its last line.
        const id = (await listed(page, row.table)) ?? printed(ran.stdout);
        await page.close();
        if (id === undefined) {
            return [
                `\`/${row.table}\` links to no row, and the command's last line is no id; ` +
                    'have it print the id of a row it made, last',
            ];
        }
        ids.set(row.table, id);
        return [];
    }
    try {
        await visit(page, row.form);
        for (const { name, kind, value } of row.values) {
            const control = page.locator(`#field-${name}`);
            if (kind === 'tick') {
                await control.setChecked(value === 'true');
            } else if (kind === 'choice') {
                await control.selectOption(value);
            } else if (kind === 'found') {
                // The row of the table `value` names, made before this one, by its id.
                await control.fill(`#${ids.get(value) ?? ''}`);
            } else if (kind === 'first') {
                const first = await control.locator('option:not([value=""])').first().getAttribute('value');
                await control.selectOption(first);
            } else {
                await control.fill(value);
            }
        }
        // The form that holds the controls: a page may have another, as a list's search.
        const first = row.values[0]?.name;
        const forms = page.locator('main form');
        const form = first === undefined ? forms : forms.filter({ has: page.locator(`#field-${first}`) });
        await Promise.all([
            page.waitForResponse((response) => response.request().method() === 'POST'),
            form.locator('button[type="submit"]').click(),
        ]);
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
            if (row.keys.length > 0 && landed() === undefined) {
                await visit(page, `/${row.table}/${id}`);
            }
            for (const key of row.keys) {
                const shown = await page.locator(`[data-field="${key}"]`).innerText();
                ids.set(`${row.table}.${key}`, shown.trim());
            }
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

/**
 * The address of the last link to a page at `path` that the mails the queue's worker
 * sends hold, on this server: only the app may sign one.
 */
function mailed(path: string): string | undefined {
    // The log mailer writes a mail at `info`, which the audit's level would hide.
    const env = { ...process.env, LOG_LEVEL: 'info' };
    const ran = spawnSync(binary, ['queue:work', '--stop-when-empty'], { encoding: 'utf8', env });
    const start = path.split('{')[0] ?? path;
    const links = `${ran.stdout}${ran.stderr}`.match(/https?:\/\/[^\s"\\]+/g) ?? [];
    const link = links.filter((one) => new URL(one).pathname.startsWith(start)).at(-1);
    return link === undefined ? undefined : `${new URL(link).pathname}${new URL(link).search}`;
}

/** The id a command printed as its last line, when that line is a whole number and no more. */
function printed(out: string): string | undefined {
    const last = out.trim().split('\n').at(-1)?.trim() ?? '';
    return /^\d+$/.test(last) ? last : undefined;
}

/** The id of the first row the list of `table` links to, unless a form refused it. */
async function listed(page: Page, table: string): Promise<string | undefined> {
    if ((await page.locator('[aria-invalid="true"]').count()) > 0) {
        return undefined;
    }
    await visit(page, `/${table}`);
    const links = await page.locator('a').evaluateAll((all) => all.map((one) => one.getAttribute('href') ?? ''));
    return links.map((link) => new RegExp(`^/${table}/(\\d+)$`).exec(link)?.[1]).find((id) => id !== undefined);
}

/** What the page at `at` is, once it is drawn and still. */
async function seen(page: Page, at: string) {
    const thrown: string[] = [];
    page.on('pageerror', (error) => thrown.push(error.message));
    const answer = await visit(page, at);
    // A block that comes after its page is a part of what is judged.
    // One that waits until it is seen is brought into view.
    await page.waitForFunction(() => {
        const held = document.querySelector('[data-lazy], [data-lazy__visible]');
        held?.scrollIntoView();
        return held === null;
    });
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.evaluate(async () => {
        await document.fonts.ready;
        // One that goes on for good, as a skeleton's does, has no end to wait for.
        const ending = document.getAnimations()
            .filter((animation) => Number.isFinite(animation.effect?.getComputedTiming().endTime));
        await Promise.allSettled(ending.map((animation) => animation.finished));
    });
    const found = await page.evaluate(() => ({
        opened: document.querySelector('[data-view]')?.getAttribute('data-view'),
        // Its name ends in whose page it is.
        layout: (document.querySelector('meta[name="tessera-layout"]')?.getAttribute('content') ?? '').replace(
            /-[^-]*$/,
            '',
        ),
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
