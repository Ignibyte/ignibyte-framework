/**
 * Opens each side of each likeness in one Chromium, with no server behind it,
 * writes its picture and measures what is on it. `measured.json` is what
 * `ignibyte` judges: nothing is judged here.
 *
 * `ignibyte vibe likeness` writes this file afresh on every run.
 */

import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { chromium, type Page } from '@playwright/test';

/** Where something stands, in pixels from the content's own corner. */
type Box = { left: number; top: number; right: number; bottom: number };

/** One side as it was drawn, or why it was not. */
type Side = {
    failed?: string;
    width: number;
    height: number;
    words: { text: string; line: number; at: Box }[];
    parts: { kind: string; name: string; at: Box }[];
    ink: string[];
};

const NONE: Side = { width: 0, height: 0, words: [], parts: [], ink: [] };

/** The width a draft is drawn at. */
const WIDTH = 1280;

/** The address both sides are opened at, which no name server knows. */
const ORIGIN = 'http://likeness.invalid';

const HTML = `<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="/draw.css"></head>
<body><div id="app"></div><script type="module" src="/draw.js"></script></body></html>`;

const here = import.meta.dirname;
const names = process.argv.slice(2);
const browser = await chromium.launch();

try {
    const context = await browser.newContext({
        viewport: { width: WIDTH, height: 900 },
        reducedMotion: 'reduce',
        colorScheme: 'light',
        locale: 'en-US',
        timezoneId: 'UTC',
    });
    await context.route('**/*', async (route) => {
        const url = new URL(route.request().url());
        const built = path.join(here, 'built', url.pathname);
        if (url.origin === ORIGIN && /^\/(draft|page)\//.test(url.pathname)) {
            await route.fulfill({ contentType: 'text/html', body: HTML });
        } else if (url.origin === ORIGIN && existsSync(built)) {
            await route.fulfill({ path: built });
        } else {
            await route.abort();
        }
    });
    const likenesses = [];
    for (const name of names) {
        likenesses.push({
            name,
            draft: await drawn('draft', name, '#app'),
            page: await drawn('page', name, '[data-region="main"]'),
        });
    }
    writeFileSync(path.join(here, 'measured.json'), `${JSON.stringify(likenesses, null, 1)}\n`);

    /** One side of `name`, whose content is in the element `root`. */
    async function drawn(side: string, name: string, root: string): Promise<Side> {
        const page = await context.newPage();
        const errors: string[] = [];
        page.on('pageerror', (error) => errors.push(error.message));
        try {
            await page.goto(`${ORIGIN}/${side}/${name}`);
            // A page with an error draws nothing, so this answers for both.
            await page.waitForSelector(`${root} h1`, { timeout: 5_000 }).catch(() => undefined);
            await page.evaluate(async () => {
                await document.fonts.ready;
                await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
            });
            const [error] = errors;
            if (error !== undefined) {
                return { ...NONE, failed: error };
            }
            if ((await page.locator(`${root} h1`).count()) === 0) {
                return { ...NONE, failed: 'it draws no title' };
            }
            await widened(page, root);
            return await measured(page, root, path.join(here, `${name}.${side}.png`));
        } finally {
            await page.close();
        }
    }
} finally {
    await browser.close();
}

/**
 * Widens the window by what the layout has beside `root`, a sidebar say, so
 * the page has the width its draft was drawn at.
 */
async function widened(page: Page, root: string): Promise<void> {
    const room = await page
        .locator(root)
        .evaluate((element) => element.parentElement?.clientWidth ?? document.documentElement.clientWidth);
    if (room > 0 && room < WIDTH) {
        await page.setViewportSize({ width: WIDTH + WIDTH - room, height: 900 });
    }
}

/** Measures the content of `root` on `page`, and writes the picture `file`. */
async function measured(page: Page, root: string, file: string): Promise<Side> {
    const picture = await page.screenshot({ path: file, fullPage: true, animations: 'disabled' });
    const found = await page.evaluate(read, root);
    const ink = await page.evaluate(inked, { picture: picture.toString('base64'), at: found.content });
    const { content } = found;
    return {
        width: content.right - content.left,
        height: content.bottom - content.top,
        words: found.words,
        parts: found.parts,
        ink,
    };
}

/** The words and the parts of `root`, in the document's order. Runs in the page. */
function read(root: string) {
    const PARTS = 'h1,h2,h3,h4,h5,h6,a,button,input,select,textarea,table,img,svg,canvas';
    const top = document.querySelector(root);
    if (!top) {
        throw new Error(`there is no ${root}`);
    }
    const plain = (text: string) => text.replace(/\s+/g, ' ').trim();
    const box = (rect: DOMRect): Box => ({
        left: rect.left + window.scrollX,
        top: rect.top + window.scrollY,
        right: rect.right + window.scrollX,
        bottom: rect.bottom + window.scrollY,
    });
    const both = (one: Box, other: Box): Box => ({
        left: Math.min(one.left, other.left),
        top: Math.min(one.top, other.top),
        right: Math.max(one.right, other.right),
        bottom: Math.max(one.bottom, other.bottom),
    });
    const seen = (at: Box) => at.right - at.left > 1 && at.bottom - at.top > 1;
    const shown = (element: Element) => element.checkVisibility({ opacityProperty: true, visibilityProperty: true });

    // A line is what stands in one block: words set in it, bold or linked, are
    // of the same line.
    const lines: Element[] = [];
    const lineOf = (node: Node): number => {
        let block = node.parentElement ?? top;
        while (block !== top && ['inline', 'contents'].includes(getComputedStyle(block).display)) {
            block = block.parentElement ?? top;
        }
        const held = lines.indexOf(block);
        return held === -1 ? lines.push(block) - 1 : held;
    };

    const words: { text: string; line: number; at: Box }[] = [];
    const walker = document.createTreeWalker(top, NodeFilter.SHOW_TEXT);
    let open = false;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const parent = node.parentElement;
        const text = node.textContent ?? '';
        if (!parent || !shown(parent) || parent.closest('select, textarea, script, style')) {
            continue;
        }
        const line = lineOf(node);
        for (const match of text.matchAll(/\s+|\S+/g)) {
            if (match[0].trim() === '') {
                open = false;
                continue;
            }
            const range = document.createRange();
            range.setStart(node, match.index);
            range.setEnd(node, match.index + match[0].length);
            const at = box(range.getBoundingClientRect());
            if (!seen(at)) {
                continue;
            }
            const last = words.at(-1);
            // `{count}%` is two nodes and one word. A pill and what follows it
            // are not: there is space between them, if none in the text.
            const touching = last && at.left - last.at.right < 1 && at.top < last.at.bottom;
            if (open && touching && last.line === line) {
                last.text += match[0];
                last.at = both(last.at, at);
            } else {
                words.push({ text: match[0], line, at });
            }
            open = true;
        }
    }

    const parts: { kind: string; name: string; at: Box }[] = [];
    for (const element of top.querySelectorAll(PARTS)) {
        const at = box(element.getBoundingClientRect());
        const within = element.parentElement?.closest('button, svg, [role="checkbox"]');
        if (!shown(element) || !seen(at) || (within && element.matches('svg, img'))) {
            continue;
        }
        const text = plain(element.textContent ?? '');
        if (element.matches('h1,h2,h3,h4,h5,h6')) {
            parts.push({ kind: 'heading', name: text, at });
        } else if (element.matches('[role="checkbox"]')) {
            parts.push({ kind: 'field', name: 'checkbox', at });
        } else if (element.matches('a')) {
            parts.push({ kind: 'link', name: text, at });
        } else if (element.matches('button')) {
            parts.push({ kind: 'button', name: text, at });
        } else if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) {
            const said = element.type === 'checkbox' ? '' : element.value || element.placeholder;
            parts.push({ kind: 'field', name: plain(`${element.type} ${said}`), at });
        } else if (element instanceof HTMLSelectElement) {
            parts.push({ kind: 'field', name: plain(`select ${element.selectedOptions[0]?.text ?? ''}`), at });
        } else if (element.matches('table')) {
            parts.push({ kind: 'table', name: '', at });
        } else {
            parts.push({ kind: 'picture', name: '', at });
        }
    }

    // A heading is as wide as what it stands in, however little it says: its
    // words are content, and the rest of its box is nothing drawn.
    const all = [...words, ...parts.filter(({ kind }) => kind !== 'heading')].map(({ at }) => at);
    const content = all.reduce(both);
    const inside = (at: Box): Box => ({
        left: at.left - content.left,
        top: at.top - content.top,
        right: at.right - content.left,
        bottom: at.bottom - content.top,
    });
    return {
        content,
        words: words.map((word) => ({ ...word, at: inside(word.at) })),
        parts: parts.map((part) => ({ ...part, at: inside(part.at) })),
    };
}

/**
 * The part `at` of a picture as a grid, `#` where something is drawn and `.`
 * where it is one shade. Runs in the page.
 */
async function inked({ picture, at }: { picture: string; at: Box }): Promise<string[]> {
    const CELLS = 48;
    const STEP = 12;
    const bytes = Uint8Array.from(atob(picture), (character) => character.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const brush = canvas.getContext('2d');
    if (!brush) {
        throw new Error('the browser has no canvas');
    }
    brush.drawImage(bitmap, 0, 0);
    const { data } = brush.getImageData(0, 0, bitmap.width, bitmap.height);
    const across = (at.right - at.left) / CELLS;
    const down = (at.bottom - at.top) / CELLS;
    const rows: string[] = [];
    for (let row = 0; row < CELLS; row += 1) {
        let cells = '';
        for (let column = 0; column < CELLS; column += 1) {
            let darkest = 255;
            let lightest = 0;
            for (let y = Math.floor(at.top + row * down); y < at.top + (row + 1) * down; y += 1) {
                for (let x = Math.floor(at.left + column * across); x < at.left + (column + 1) * across; x += 1) {
                    const index = (y * bitmap.width + x) * 4;
                    const shade =
                        (data[index] ?? 255) * 0.3 + (data[index + 1] ?? 255) * 0.59 + (data[index + 2] ?? 255) * 0.11;
                    darkest = Math.min(darkest, shade);
                    lightest = Math.max(lightest, shade);
                }
            }
            cells += lightest - darkest > STEP ? '#' : '.';
        }
        rows.push(cells);
    }
    return rows;
}
