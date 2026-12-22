/**
 * Runs one round of `asked.json`, the one its argument numbers: opens each page the
 * round names in a browser, as who is to open it, and writes what it saw to
 * `seen-<number>.json`. It judges nothing: `ignibyte audit` does, empties the database
 * before each round, and writes this file afresh on every run.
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

/** An identity of the app: `guest`, `user` or `no-role`, or `role:<name>`. */
type Who = string;

interface Row {
    /** What names it in its round. */
    key: string;
    table: string;
    /** The form that makes one; none when the command does. */
    form: string | null;
    command: string[];
    values: Value[];
    /** The keys of the rows it needs first. */
    needs: string[];
    /** Who makes it. */
    who: Who;
    /** The fields whose value its page shows, which a page's parameter is. */
    keys: string[];
}

interface Visit {
    page: string;
    path: string;
    who: Who;
    /** What they are due, which says how much is looked at. */
    due: { opened?: object };
    /** The key of the row that stands in for the parameter. */
    row: string | null;
    /** The field of that row the parameter is; its id when none. */
    key: string | null;
    /** Whether it is opened by the last link to it that a mail held. */
    mailed: boolean;
}

/** WCAG 2.1 A and AA, and nothing turned off. */
const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'];

const here = import.meta.dirname;
const asked: {
    identities: Who[];
    home: string;
    rounds: { who: Who; rows: Row[]; visits: Visit[] }[];
} = JSON.parse(readFileSync(path.join(here, 'asked.json'), 'utf8'));
const nth = process.argv[2] ?? '';
const round = asked.rounds[Number(nth)];
if (round === undefined) {
    throw new Error(`asked.json has no round ${nth}`);
}

await served(async () => {
    const browser = await chromium.launch();
    try {
        // Everyone is there before the first row: a form may offer the users of a role.
        const contexts = new Map<Who, BrowserContext>();
        const users = [];
        for (const who of asked.identities) {
            const context = await browser.newContext({ baseURL: origin });
            contexts.set(who, context);
            if (who !== 'guest') {
                users.push({ who, id: await signedIn(context, who) });
            }
        }
        const as = (who: Who): BrowserContext => {
            const context = contexts.get(who);
            if (context === undefined) {
                throw new Error(`the app has no identity ${who}`);
            }
            return context;
        };
        const ids = new Map<string, string>();
        const rows = [];
        const unmade = new Set<string>();
        for (const row of round.rows) {
            // Its form would offer nothing to choose.
            if (row.needs.some((key) => unmade.has(key))) {
                unmade.add(row.key);
                continue;
            }
            const refused = await made(await as(row.who).newPage(), row, ids);
            if (refused.length > 0) {
                unmade.add(row.key);
            }
            rows.push({ key: row.key, refused });
        }
        const visits = [];
        for (const visit of round.visits) {
            const id = visit.row === null ? '' : ids.get(visit.key === null ? visit.row : `${visit.row}.${visit.key}`);
            if (id === undefined) {
                continue;
            }
            const at = visit.mailed ? mailed(visit.path) : visit.path.replace(/\{[^}]*\}/, id);
            if (at === undefined) {
                continue;
            }
            const opens = visit.due.opened !== undefined;
            // A refusal's page is judged as itself, so it is opened once.
            for (const theme of opens ? (['light', 'dark'] as const) : (['light'] as const)) {
                const page = await as(visit.who).newPage();
                // Picked, as a visitor picks it: an app may begin in one mode whatever the system's is.
                await page.addInitScript((mode) => localStorage.setItem('theme', mode), theme);
                await page.emulateMedia({ colorScheme: theme });
                visits.push({
                    page: visit.page,
                    asked: visit.path,
                    who: visit.who,
                    path: at,
                    row: visit.row === null ? null : { key: visit.row, id },
                    theme,
                    ...(await seen(page, at, opens)),
                });
                await page.close();
            }
        }
        writeFileSync(path.join(here, `seen-${nth}.json`), JSON.stringify({ who: round.who, users, rows, visits }, null, 2));
    } finally {
        await browser.close();
    }
});

/** Signs a new user who is `who` in to `context`, and returns their id, which their own page names. */
async function signedIn(context: BrowserContext, who: Who): Promise<string> {
    await signIn(await context.newPage(), who.startsWith('role:') ? who.slice('role:'.length) : null);
    const page = await context.newPage();
    await visit(page, asked.home);
    const { whose } = await stands(page);
    await page.close();
    return whose;
}

/** The layout `page` stands in and whose it is, as the server wrote them: `app-12`, or `public-guest`. */
async function stands(page: Page): Promise<{ layout: string; whose: string }> {
    const named = page.locator('meta[name="tessera-layout"]');
    const content = (await named.count()) === 0 ? '' : ((await named.first().getAttribute('content')) ?? '');
    const at = content.lastIndexOf('-');
    return at < 0 ? { layout: content, whose: '' } : { layout: content.slice(0, at), whose: content.slice(at + 1) };
}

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
        ids.set(row.key, id);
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
                // The row `value` names, made before this one, by its id.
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
            ids.set(row.key, id);
            if (row.keys.length > 0 && landed() === undefined) {
                await visit(page, `/${row.table}/${id}`);
            }
            for (const key of row.keys) {
                const shown = await page.locator(`[data-field="${key}"]`).innerText();
                ids.set(`${row.key}.${key}`, shown.trim());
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

/** The address `url` has on this server, or the whole of it on another. */
function local(url: string): string {
    const whole = new URL(url);
    return whole.origin === origin ? `${whole.pathname}${whole.search}` : url;
}

/** Each redirect that led to `answer`, in order, as the server sent it. */
async function hops(answer: Response | null): Promise<{ status: number; to: string }[]> {
    const out = [];
    for (let one = answer?.request().redirectedFrom() ?? null; one !== null; one = one.redirectedFrom()) {
        const sent = await one.response();
        const to = (await sent?.headerValue('location')) ?? '';
        out.unshift({ status: sent?.status() ?? 0, to: local(new URL(to, one.url()).href) });
    }
    return out;
}

/** What the page at `at` is, once it is drawn and still; whether it breaks a rule is asked when it `opens`. */
async function seen(page: Page, at: string, opens: boolean) {
    const thrown: string[] = [];
    page.on('pageerror', (error) => thrown.push(error.message));
    const answer = await visit(page, at);
    const redirects = await hops(answer);
    const { layout, whose } = await stands(page);
    // The last address that answered, whatever a script then shows.
    const came = { status: answer?.status() ?? 0, redirects, at: local(answer?.url() ?? page.url()), layout, whose };
    if (!opens) {
        const view = page.locator('[data-view]');
        const opened = (await view.count()) === 0 ? null : await view.first().getAttribute('data-view');
        return { ...came, opened, regions: [], thrown, violations: [] };
    }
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
        regions: [...document.querySelectorAll('[data-region]')].map((one) => one.getAttribute('data-region') ?? ''),
    }));
    // A contrast the engine could not measure is a fault too: a check that did not run is not a pass.
    const { violations, incomplete } = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const faults = [...violations, ...incomplete.filter(({ id }) => id === 'color-contrast')];
    return {
        ...came,
        opened: found.opened ?? null,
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
