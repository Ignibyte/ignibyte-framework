/**
 * A feed: the trial's announcements as JSON at `/api/v1/notices`, two to a page,
 * and as XML at `/feeds/notices.xml`. It gives anyone the title, the body and
 * the urgency of each, never the cost an admin sets, refuses a bad parameter
 * with 400 and a missing row with 404 in its own format, writes XML that holds
 * to its schema whatever the text holds, and answers an unchanged read 304.
 */

import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { createUser, signIn, signOut } from '../account';
import { expect, test, type Page } from '../guard';
import { trial } from '../trial';

/** The schema the XML holds to, which the recipe writes beside the feed's spec. */
const SCHEMA = path.join(trial, 'feeds', 'notices.xsd');

/** Posts an announcement as a new admin, then signs out: its id. */
async function posted(page: Page, title: string, urgent = false): Promise<string> {
  await signIn(page, createUser('Feed', 'admin'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Body').fill(`About ${title}`);
  if (urgent) await page.getByLabel('Urgent').check();
  await page.getByLabel('Cost').fill('2468.13');
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  const id = new URL(page.url()).pathname.replace('/announcements/', '');
  await signOut(page);
  return id;
}

/** Whether `xml` holds to the feed's schema, as `xmllint` says: its verdict. */
function validated(xml: string): { status: number | null; said: string } {
  const folder = mkdtempSync(path.join(tmpdir(), 'feed-'));
  const file = path.join(folder, 'notices.xml');
  writeFileSync(file, xml);
  const run = spawnSync('xmllint', ['--noout', '--schema', SCHEMA, file], { encoding: 'utf8' });
  return { status: run.status, said: run.stderr };
}

test('a feed gives what anyone may see of a row, and no cost and no cookie', async ({ page }) => {
  const id = await posted(page, 'Feed fields alone');
  const one = await page.request.get(`/api/v1/notices/${id}`);
  expect(one.status()).toBe(200);
  expect(one.headers()['content-type']).toBe('application/json');
  expect(one.headers()['set-cookie']).toBeUndefined();
  expect(await one.json()).toEqual({
    id: Number(id),
    title: 'Feed fields alone',
    body: 'About Feed fields alone',
    urgent: false,
  });
  const list = await page.request.get('/api/v1/notices');
  const xml = await page.request.get('/feeds/notices.xml');
  for (const answer of [one, list, xml]) {
    expect(await answer.text()).not.toContain('2468');
    expect(await answer.text()).not.toContain('cost');
  }
  for (const row of (await list.json()).data) {
    expect(Object.keys(row).sort()).toEqual(['body', 'id', 'title', 'urgent']);
  }
});

test('the JSON is paged by two in title order, and narrowed by urgency', async ({ page }) => {
  await posted(page, 'Feed paged one', true);
  await posted(page, 'Feed paged two', true);
  const first = await (await page.request.get('/api/v1/notices')).json();
  expect(first.per_page).toBe(2);
  expect(first.page).toBe(1);
  expect(first.data).toHaveLength(2);
  const total: number = first.total;
  const pages = Math.ceil(total / 2);
  const titles: string[] = [];
  for (let at = 1; at <= pages; at += 1) {
    const answer = await (await page.request.get(`/api/v1/notices?page=${at}`)).json();
    expect(answer.total).toBe(total);
    titles.push(...answer.data.map((row: { title: string }) => row.title));
  }
  expect(titles).toHaveLength(total);
  expect(titles).toEqual([...titles].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)));
  const past = await (await page.request.get(`/api/v1/notices?page=${pages + 1}`)).json();
  expect(past.data).toEqual([]);
  const urgent = await (await page.request.get('/api/v1/notices?urgent=true&page=1')).json();
  expect(urgent.total).toBeGreaterThanOrEqual(2);
  expect(urgent.total).toBeLessThan(total + 1);
  for (const row of urgent.data) expect(row.urgent).toBe(true);
});

test('a bad parameter is 400 and a missing row 404, each in its feed’s format', async ({ page }) => {
  const bad: [string, string][] = [
    ['/api/v1/notices?page=x', '`page` is `x`'],
    ['/api/v1/notices?page=0', '`page` is `0`'],
    ['/api/v1/notices?page=99999999999999999999', 'a page is a whole number from 1'],
    ['/api/v1/notices?urgent=maybe', '`urgent` is `maybe`, and it takes `true` or `false`'],
    ['/api/v1/notices?nothing=1', '`nothing` is no parameter of this feed'],
    ['/api/v1/notices?urgent=true&urgent=false', '`urgent` is given twice'],
    ['/api/v1/notices?title=%zz', 'not a byte'],
    ['/api/v1/notices/x', '`x` is no row’s id'.replace('’', "'")],
    ['/api/v1/notices/1?page=1', '`page` is no parameter of this feed, which takes none'],
  ];
  for (const [address, says] of bad) {
    const answer = await page.request.get(address);
    expect(answer.status(), address).toBe(400);
    expect(answer.headers()['content-type'], address).toBe('application/json');
    expect((await answer.json()).error, address).toContain(says);
  }
  const missing = await page.request.get('/api/v1/notices/987654321');
  expect(missing.status()).toBe(404);
  expect(await missing.json()).toEqual({ error: 'the feed has no such row' });
  const refused = await page.request.get('/feeds/notices.xml?page=1');
  expect(refused.status()).toBe(400);
  expect(refused.headers()['content-type']).toBe('application/xml; charset=utf-8');
  const said = await refused.text();
  expect(said).toContain('<error>`page` is no parameter of this feed, which takes `urgent`</error>');
  expect(validated(said).status).toBe(0);
});

test('the XML holds to its schema whatever a title holds', async ({ page }) => {
  const title = 'Odd <b>&amp; "quoted" \'it\' ]]> \u0001\u0008 tab\there 🚚';
  const id = await posted(page, title, true);
  const answer = await page.request.get('/feeds/notices.xml');
  expect(answer.status()).toBe(200);
  const xml = await answer.text();
  expect(xml).toContain(`<announcement id="${id}">`);
  const check = validated(xml);
  expect(check.said).toContain('validates');
  expect(check.status).toBe(0);
  const row = await (await page.request.get(`/api/v1/notices/${id}`)).json();
  // The form keeps what was typed, so the XML has characters to leave out.
  expect(row.title).toContain('\u0001');
  const kept = row.title.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, '');
  const written = kept
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');
  expect(xml).toContain(`<title>${written}</title>`);
});

test('an unchanged feed is 304 to its tag, and a changed one is not', async ({ page }) => {
  const first = await page.request.get('/feeds/notices.xml');
  const tag = first.headers().etag;
  expect(tag).toMatch(/^"[0-9a-f]{16}"$/);
  expect(first.headers()['cache-control']).toBe('no-cache');
  const again = await page.request.get('/feeds/notices.xml', { headers: { 'If-None-Match': tag } });
  expect(again.status()).toBe(304);
  expect(again.headers().etag).toBe(tag);
  expect(await again.text()).toBe('');
  const head = await page.request.head('/feeds/notices.xml', { headers: { 'If-None-Match': tag } });
  expect([head.status(), head.headers().etag, head.headers()['content-length']]).toEqual([304, tag, undefined]);
  await posted(page, 'Feed changed');
  const changed = await page.request.get('/feeds/notices.xml', { headers: { 'If-None-Match': tag } });
  expect(changed.status()).toBe(200);
  expect(changed.headers().etag).not.toBe(tag);
  const json = await page.request.get('/api/v1/notices');
  const unchanged = await page.request.get('/api/v1/notices', {
    headers: { 'If-None-Match': `W/${json.headers().etag}, "other"` },
  });
  expect(unchanged.status()).toBe(304);
});
