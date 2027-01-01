/**
 * A field of files: a task keeps up to three attachments, each a PDF or a PNG of
 * at most a megabyte, and an announcement one picture. A file is added and
 * removed on its row's page, refused at the field when it is of the wrong kind,
 * too large or one too many, given back with its kind, a tag and ranges to
 * whoever may read the row, and gone with the row.
 */

import { existsSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';

import { createUser, signIn, signOut } from '../account';
import { expect, test, type Page } from '../guard';
import { trial } from '../trial';

/** A PNG of one pixel. */
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==',
  'base64',
);

/** A PDF with nothing on its page. */
const PDF = Buffer.from(
  '%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[]/Count 0>>endobj\n' +
    'trailer<</Root 1 0 R>>\n%%EOF\n',
);

/** A GIF of one pixel, a kind a task does not keep. */
const GIF = Buffer.from('R0lGODlhAQABAIAAAP///wAAACH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==', 'base64');

/** A file a task cannot keep, for it is a byte past a megabyte. */
const LARGE = Buffer.concat([PNG, Buffer.alloc(1024 * 1024 + 1 - PNG.length)]);

/** The files the disk holds of the task `id`. */
function stored(id: string): string[] {
  const folder = path.join(trial, 'storage', 'app', 'scenarios', 'tasks', id, 'attachments');
  return existsSync(folder) ? readdirSync(folder).sort() : [];
}

/** Adds a task with `title` as the signed-in user: its id. */
async function tasked(page: Page, title: string): Promise<string> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  return new URL(page.url()).pathname.split('/').pop() ?? '';
}

/** Adds `buffer`, named `name`, to the attachments on the task's page that is open,
 * and waits for the page to be drawn again. */
async function attach(page: Page, name: string, mimeType: string, buffer: Buffer): Promise<void> {
  await page.getByLabel('A file to add to Attachments').setInputFiles({ name, mimeType, buffer });
  await drawnAgain(page, () => page.getByRole('button', { name: 'Add', exact: true }).click());
}

/** Does `act`, and waits for the page that is open to be read again. */
async function drawnAgain(page: Page, act: () => Promise<void>): Promise<void> {
  const at = new URL(page.url()).pathname;
  const drawn = page.waitForResponse(
    (answer) => answer.request().method() === 'GET' && new URL(answer.url()).pathname === at,
  );
  await act();
  await drawn;
}

/** The addresses of the task's attachments, as its page links them. */
async function addresses(page: Page): Promise<string[]> {
  const links = page.locator('[data-field="attachments"] li > a');
  return links.evaluateAll((all) => all.map((link) => link.getAttribute('href') ?? ''));
}

test('a file is added, shown and given back with its kind, its tag and ranges', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Mend the gate');
  await attach(page, 'plan.png', 'image/png', PNG);
  await expect(page).toHaveURL(`/tasks/${id}`);
  // The chooser is empty again, so the same file is not sent twice.
  const chosen = page.getByLabel('A file to add to Attachments');
  expect(await chosen.evaluate((input: HTMLInputElement) => input.files?.length ?? 0)).toBe(0);
  await attach(page, 'notes.pdf', 'application/pdf', PDF);
  const field = page.locator('[data-field="attachments"]');
  await expect(field.getByRole('img', { name: 'Attachments 1' })).toBeVisible();
  await expect(field.getByRole('link', { name: /Attachments 2 \(PDF, \d+ B\)/ })).toBeVisible();
  expect(stored(id)).toHaveLength(2);

  const [image] = await addresses(page);
  const whole = await page.request.get(image);
  expect(whole.status()).toBe(200);
  expect(whole.headers()['content-type']).toBe('image/png');
  const tag = whole.headers().etag ?? '';
  expect(tag).toMatch(/^"[^"]+"$/);
  expect((await whole.body()).equals(PNG)).toBe(true);

  for (const said of [tag, `W/${tag}`, `"another", ${tag}`, '*']) {
    const same = await page.request.get(image, { headers: { 'If-None-Match': said } });
    expect(same.status(), said).toBe(304);
    const head = await page.request.head(image, { headers: { 'If-None-Match': said } });
    expect([head.status(), head.headers()['content-length']], said).toEqual([304, undefined]);
  }
  const other = await page.request.get(image, { headers: { 'If-None-Match': '"another"' } });
  expect(other.status()).toBe(200);
  const head = await page.request.head(image);
  expect([head.status(), head.headers().etag, head.headers()['content-length']]).toEqual([200, tag, `${PNG.length}`]);
  const part = await page.request.get(image, { headers: { Range: 'bytes=0-9' } });
  expect(part.status()).toBe(206);
  expect(part.headers()['content-range']).toBe(`bytes 0-9/${PNG.length}`);
  expect((await part.body()).equals(PNG.subarray(0, 10))).toBe(true);
  const past = await page.request.get(image, { headers: { Range: 'bytes=999999-' } });
  expect(past.status()).toBe(416);
});

test('a file that the disk has lost is 404, whatever tag asks for it', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Look for the plan');
  await attach(page, 'plan.png', 'image/png', PNG);
  const [image] = await addresses(page);
  const [name] = stored(id);
  // The page shows the picture, and may be fetching it still.
  await page.goto('/tasks');
  rmSync(path.join(trial, 'storage', 'app', 'scenarios', 'tasks', id, 'attachments', name));
  for (const said of [`"${name}"`, '*']) {
    expect((await page.request.get(image, { headers: { 'If-None-Match': said } })).status(), said).toBe(404);
  }
});

test('a wrong kind, a file too large and one too many are refused at the field', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'File the papers');
  const field = page.locator('[data-field="attachments"]');
  await attach(page, 'plan.png', 'image/png', Buffer.from('not a picture at all'));
  await expect(field.getByRole('alert')).toContainText('must be a file of type');
  await attach(page, 'wave.gif', 'image/gif', GIF);
  await expect(field.getByRole('alert')).toContainText('must be a file of type');
  await attach(page, 'large.png', 'image/png', LARGE);
  await expect(field.getByRole('alert')).toContainText('1024 kilobytes');
  expect(stored(id)).toHaveLength(0);

  for (const name of ['a.png', 'b.png', 'c.png']) {
    await attach(page, name, 'image/png', PNG);
  }
  await expect(field.getByRole('img')).toHaveCount(3);
  await expect(page.getByLabel('A file to add to Attachments')).toHaveCount(0);
  // A post past the form, as a second tab's would be, is refused too.
  const token = await page.locator('input[name="_token"]').first().inputValue();
  const fourth = await page.request.post(`/tasks/${id}/attachments`, {
    multipart: { _token: token, attachments: { name: 'd.png', mimeType: 'image/png', buffer: PNG } },
    maxRedirects: 0,
  });
  expect(fourth.status()).toBe(302);
  await page.reload();
  await expect(field.getByRole('alert')).toContainText('It holds 3 files already');
  expect(stored(id)).toHaveLength(3);
});

test('two adds at once to the last place keep one file, and leave none of the other', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Race for the place');
  await attach(page, 'a.png', 'image/png', PNG);
  await attach(page, 'b.png', 'image/png', PNG);
  const token = await page.locator('input[name="_token"]').first().inputValue();
  const post = () =>
    page.request.post(`/tasks/${id}/attachments`, {
      multipart: { _token: token, attachments: { name: 'c.png', mimeType: 'image/png', buffer: PNG } },
      maxRedirects: 0,
    });
  await Promise.all([post(), post()]);
  await page.reload();
  await expect(page.locator('[data-field="attachments"]').getByRole('img')).toHaveCount(3);
  expect(stored(id)).toHaveLength(3);
});

test('a file is for who may read its row, and its removal for who may write it', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Keep it to me');
  await attach(page, 'plan.png', 'image/png', PNG);
  const [image] = await addresses(page);
  const name = image.split('/').pop() ?? '';

  await signOut(page);
  await signIn(page, createUser('Ben'));
  expect((await page.request.get(image)).status()).toBe(404);
  const other = await tasked(page, 'Mine');
  expect((await page.request.get(`/tasks/${other}/attachments/${name}`)).status()).toBe(404);
  const token = await page.locator('input[name="_token"]').first().inputValue();
  const taken = await page.request.post(`/tasks/${id}/attachments/${name}`, {
    form: { _token: token, _method: 'DELETE' },
    maxRedirects: 0,
  });
  expect(taken.status()).toBe(404);
  expect(stored(id)).toHaveLength(1);

  // Anyone signed in reads an announcement; an admin adds its picture.
  await signOut(page);
  await signIn(page, createUser('Nora', 'admin'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('The yard is open');
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  const notice = new URL(page.url()).pathname;
  await expect(page.getByLabel('A file to add to Picture')).toHaveCount(1);
  await signOut(page);
  await signIn(page, createUser('Ben'));
  await page.goto(notice);
  await expect(page.getByLabel('A file to add to Picture')).toHaveCount(0);
  const posted = await page.request.post(`${notice}/picture`, {
    multipart: {
      _token: await page.locator('input[name="_token"]').first().inputValue(),
      picture: { name: 'p.png', mimeType: 'image/png', buffer: PNG },
    },
    maxRedirects: 0,
  });
  expect(posted.status()).toBe(403);

  // An editor writes announcements, and the picture is an admin's alone.
  await signOut(page);
  await signIn(page, createUser('Eve', 'editor'));
  await page.goto(notice);
  await expect(page.getByRole('link', { name: 'Edit' })).toHaveCount(1);
  await expect(page.getByLabel('A file to add to Picture')).toHaveCount(0);
  const edited = await page.request.post(`${notice}/picture`, {
    multipart: {
      _token: await page.locator('input[name="_token"]').first().inputValue(),
      picture: { name: 'p.png', mimeType: 'image/png', buffer: PNG },
    },
    maxRedirects: 0,
  });
  expect(edited.status()).toBe(403);
});

test('a removed file and a deleted row leave nothing on the disk', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Clear the shed');
  await attach(page, 'a.png', 'image/png', PNG);
  await attach(page, 'b.pdf', 'application/pdf', PDF);
  const [first] = await addresses(page);
  const remove = page.locator('[data-field="attachments"] li').first().getByRole('button', { name: 'Remove' });
  await drawnAgain(page, () => remove.click());
  await expect(page.locator('[data-field="attachments"] li')).toHaveCount(1);
  expect(stored(id)).toHaveLength(1);
  expect((await page.request.get(first)).status()).toBe(404);

  await page.getByRole('button', { name: 'Delete' }).click();
  await expect(page).toHaveURL('/tasks');
  expect(stored(id)).toHaveLength(0);
  expect(existsSync(path.join(trial, 'storage', 'app', 'scenarios', 'tasks', id))).toBe(false);
});
