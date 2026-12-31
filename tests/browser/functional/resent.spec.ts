/**
 * A create form that is sent again. Each drawing of one has a key: sent twice, in turn
 * or at once from two sessions of its user, it adds one row and each is answered with
 * it. Two forms with the same text are two rows. A form whose key was used, with other
 * text or whose row has gone, adds nothing, keeps what was typed and may be sent again.
 */

import { createUser, signIn, type User } from '../account';
import { expect, test, type Page } from '../guard';

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

/** What a form holds that nobody types: its session's token and its key. */
interface Keys {
  _token: string;
  _once: string;
}

/** Asks for the form at `path` as the user of `page`, and returns its keys. */
async function drawn(page: Page, path: string): Promise<Keys> {
  const html = await (await page.request.get(path)).text();
  const value = (name: string) => new RegExp(`name="${name}" value="([^"]+)"`).exec(html)?.[1] ?? '';
  const keys = { _token: value('_token'), _once: value('_once') };
  expect(keys._token, 'the token').not.toBe('');
  expect(keys._once, 'the key').toMatch(/^[0-9a-f-]{36}$/);
  return keys;
}

/** Posts `form` to `path`, and returns where the answer leads. */
async function send(page: Page, path: string, form: Record<string, string>): Promise<string> {
  const answer = await page.request.post(path, { form, maxRedirects: 0, headers: { Referer: `${new URL(page.url()).origin}${path}/create` } });
  expect(answer.status(), `the answer to a post to ${path}`).toBe(302);
  return new URL(answer.headers().location ?? '', page.url()).pathname;
}

/** How many of the notes of the user of `page` have `title`, which only their list tells. */
async function count(page: Page, title: string): Promise<number> {
  await page.goto(`/notes?search=${encodeURIComponent(title)}`);
  return page.locator('[data-slot="list-view"]').getByRole('link', { name: title, exact: true }).count();
}

test('a form sent again adds one note, and leads to it again', async ({ page }) => {
  await signIn(page, ada);
  const form = { ...(await drawn(page, '/notes/create')), title: 'Sent twice', body: 'One\nnote' };
  const first = await send(page, '/notes', form);
  expect(first).toMatch(/^\/notes\/\d+$/);
  expect(await send(page, '/notes', form)).toBe(first);
  expect(await count(page, 'Sent twice')).toBe(1);

  // The same text in a form of its own is meant, and is another note.
  const other = { ...form, ...(await drawn(page, '/notes/create')) };
  expect(await send(page, '/notes', other)).not.toBe(first);
  expect(await count(page, 'Sent twice')).toBe(2);
});

test('a form sent at once from three sessions of its user adds one note', async ({ page, browser }) => {
  await signIn(page, ada);
  // The requests of one session wait for each other, so each of these has its own.
  const sessions = [page];
  for (let more = 0; more < 2; more += 1) {
    const another = await (await browser.newContext()).newPage();
    await signIn(another, ada);
    sessions.push(another);
  }
  const { _once } = await drawn(page, '/notes/create');
  const forms = await Promise.all(
    sessions.map(async (session) => ({ ...(await drawn(session, '/notes/create')), _once, title: 'At once', body: 'One' })),
  );
  const led = await Promise.all(sessions.map((session, at) => send(session, '/notes', forms[at])));
  expect(new Set(led).size, `where they lead: ${led.join(' ')}`).toBe(1);
  expect(led[0]).toMatch(/^\/notes\/\d+$/);
  expect(await count(page, 'At once')).toBe(1);
  for (const session of sessions.slice(1)) {
    await session.context().close();
  }
});

test('a key is its user’s alone', async ({ page, browser }) => {
  await signIn(page, ada);
  const { _once, _token } = await drawn(page, '/notes/create');
  const mine = await send(page, '/notes', { _token, _once, title: 'Of one key', body: "Ada's" });
  const other = await (await browser.newContext()).newPage();
  await signIn(other, createUser('Ben'));
  const theirs = { ...(await drawn(other, '/notes/create')), _once, title: 'Of one key', body: "Ada's" };
  expect(await send(other, '/notes', theirs)).not.toBe(mine);
  expect(await count(page, 'Of one key')).toBe(1);
  expect(await count(other, 'Of one key')).toBe(1);
  await other.context().close();
});

test('another text in a form that was sent is kept, and is added when it is sent again', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/notes/create');
  const _once = await page.locator('input[name="_once"]').inputValue();
  const _token = await page.locator('form[data-slot="form-view"] input[name="_token"]').inputValue();
  await send(page, '/notes', { _token, _once, title: 'The first', body: 'Kept' });

  await page.getByLabel('Title').fill('The second');
  await page.getByLabel('Body').fill('Two\nlines');
  await page.getByRole('button', { name: 'Create note' }).click();
  const summary = page.locator('[data-error-summary]');
  await expect(summary).toContainText('This form was sent already, with other text, so nothing was added now.');
  await expect(page.getByLabel('Title')).toHaveValue('The second');
  await expect(page.getByLabel('Body')).toHaveValue('Two\nlines');
  await expect(page.locator('input[name="_once"]')).not.toHaveValue(_once);

  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  await expect(page.locator('[data-field="title"]')).toHaveText('The second');
  expect(await count(page, 'The first')).toBe(1);
  expect(await count(page, 'The second')).toBe(1);
});

test('a form whose note was deleted brings nothing back until it is sent again', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/notes/create');
  const _once = await page.locator('input[name="_once"]').inputValue();
  const _token = await page.locator('form[data-slot="form-view"] input[name="_token"]').inputValue();
  const note = await send(page, '/notes', { _token, _once, title: 'Deleted', body: 'Gone' });
  const gone = await page.request.delete(note, { form: { _token }, maxRedirects: 0 });
  expect(gone.status()).toBe(302);

  await page.getByLabel('Title').fill('Deleted');
  await page.getByLabel('Body').fill('Gone');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page.locator('[data-error-summary]')).toContainText('the note it added is there no longer');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  expect(await count(page, 'Deleted')).toBe(1);
});

test('a form from before there was a key comes back with one', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/notes/create');
  await page.locator('input[name="_once"]').evaluate((input) => input.remove());
  await page.getByLabel('Title').fill('From before');
  await page.getByLabel('Body').fill('Kept');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page.locator('[data-error-summary]')).toContainText('This form was opened before the app was updated.');
  await expect(page.getByLabel('Title')).toHaveValue('From before');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  expect(await count(page, 'From before')).toBe(1);
});

test('a parcel sent again takes no other number', async ({ page }) => {
  await signIn(page, ada);
  const parcel = { barcode: '1236', handover: 'desk', year: '2026', weight: '1.50' };
  const ticket = async (at: string) => {
    await page.goto(at);
    return Number((await page.locator('[data-field="ticket"]').innerText()).replace(/\D/g, ''));
  };
  const form = { ...(await drawn(page, '/parcels/create')), ...parcel };
  const first = await send(page, '/parcels', form);
  expect(await send(page, '/parcels', form)).toBe(first);
  const next = await send(page, '/parcels', { ...(await drawn(page, '/parcels/create')), ...parcel });
  expect(await ticket(next)).toBe((await ticket(first)) + 1);
});

test('a module’s form is the same: its book is there once, and is no other’s', async ({ page }) => {
  await signIn(page, ada);
  // The title of a book is its owner's alone, so a second row would be refused by it.
  const form = { ...(await drawn(page, '/books/create')), title: 'Sent twice', author: 'Ada', status: 'unread' };
  const first = await send(page, '/books', form);
  expect(first).toMatch(/^\/books\/\d+$/);
  expect(await send(page, '/books', form)).toBe(first);
  expect(await send(page, '/books', { ...form, title: 'Another' })).toBe('/books/create');
  await page.goto('/books/create');
  await expect(page.locator('[data-error-summary]')).toContainText('This form was sent already, with other text');
  await page.goto('/books');
  await expect(page.locator('[data-slot="list-view"]').getByRole('link', { name: 'Another' })).toHaveCount(0);
});
