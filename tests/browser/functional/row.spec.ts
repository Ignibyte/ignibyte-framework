/**
 * A page about one row, which its path names: anyone sees what the entity's
 * `[public]` names, in the layout `Public`, with nothing of a signed-in user's;
 * a signed-in user sees their own row as its crud shows it; a row there is not,
 * or that is another's, is 404 in the page's own layout; a page may say which fields it
 * shows, of the row and of the rows it refers to; and a page to print is
 * black on white, with no control, on one sheet.
 */

import { randomBytes } from 'node:crypto';

import { createUser, signIn, signOut } from '../account';
import { checkRegions, expect, gotoExpecting, test, type Page } from '../guard';

const YEAR = new Date().getUTCFullYear();

/** Posts an announcement as an admin, with a cost only admins see: its id and its body. */
async function announced(page: Page): Promise<{ id: string; body: string }> {
  const body = randomBytes(6).toString('hex');
  await signIn(page, createUser('Nora', 'admin'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('The gate is mended');
  await page.getByLabel('Body').fill(body);
  await page.getByLabel('Cost').fill('4321.09');
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  const id = new URL(page.url()).pathname.split('/').pop() ?? '';
  await signOut(page);
  return { id, body };
}

/** Adds a task with `title` as the signed-in user: its id. */
async function tasked(page: Page, title: string): Promise<string> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  return new URL(page.url()).pathname.split('/').pop() ?? '';
}

test('anyone sees what is public of a row, in the public layout', async ({ page }) => {
  const { id, body } = await announced(page);
  await page.goto(`/notices/${id}`);
  const main = page.locator('[data-region="main"]');
  await expect(main).toContainText('The gate is mended');
  await expect(main).toContainText(body);
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  await checkRegions(page);
  const html = await (await page.request.get(`/notices/${id}`)).text();
  expect(html).not.toContain('4321');
  expect(html).not.toContain('Cost');
});

test('a public page carries nothing of the signed-in user who opens it', async ({ page }) => {
  const { id } = await announced(page);
  const zed = createUser('Zebedee');
  await signIn(page, zed);
  const answer = await page.request.get(`/notices/${id}`);
  expect(answer.status()).toBe(200);
  const html = await answer.text();
  expect(html).toContain('The gate is mended');
  for (const own of ['Zebedee', zed.email, 'Account', 'Sign out']) {
    expect(html, own).not.toContain(own);
  }
  expect(html).toContain('content="public-guest"');
});

test('a row there is not is 404 in the page’s own layout', async ({ page }) => {
  await gotoExpecting(page, '/notices/987654321', 404);
  await expect(page.getByRole('heading', { level: 1, name: '404' })).toBeVisible();
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  await expect(page.locator('[data-region="header"]')).toHaveCount(1);
  await gotoExpecting(page, '/notices/99999999999999999999', 404);
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
});

test('a page to print shows the user’s row, and another’s is 404 in the print layout', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Paint the fence');
  await page.goto(`/tasks/${id}/sheet`);
  await expect(page.locator('[data-region="main"]')).toContainText('Paint the fence');
  await expect(page.locator('[data-region="header"], [data-region="nav"]')).toHaveCount(0);
  await checkRegions(page);

  await page.goto('/account');
  await signOut(page);
  await signIn(page, createUser('Bo'));
  await gotoExpecting(page, `/tasks/${id}/sheet`, 404);
  await expect(page.getByRole('heading', { level: 1, name: '404' })).toBeVisible();
  await expect(page.locator('[data-region="header"], [data-region="nav"]')).toHaveCount(0);
});

test('printed, a page is black on white with no control, on one sheet', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const id = await tasked(page, 'Paint the fence');
  await page.goto(`/tasks/${id}`);
  await page.emulateMedia({ media: 'print' });
  for (const shown of await page.locator('button, .btn, [data-region="nav"], [data-region="header"]').all()) {
    await expect(shown).toBeHidden();
  }
  await page.goto(`/tasks/${id}/sheet`);
  await page.emulateMedia({ media: 'print' });
  const colors = await page.evaluate(() =>
    [...document.querySelectorAll('main, main *')].map((one) => getComputedStyle(one).color),
  );
  expect(new Set(colors)).toEqual(new Set(['rgb(0, 0, 0)']));
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe('rgb(255, 255, 255)');
  const pdf = await page.pdf({ format: 'Letter' });
  expect(pdf.toString('latin1').match(/\/Type\s*\/Page[^s]/g)).toHaveLength(1);
});

test('a row is found by a unique field, and only the user’s own', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/parcels/create');
  await page.getByLabel('Barcode').fill('1236');
  await page.getByLabel('Year').fill(String(YEAR));
  await page.getByLabel('Weight').fill('2');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page).toHaveURL(/\/parcels\/\d+$/);
  const number = (await page.locator('[data-region="main"]').textContent())?.match(/P-\d{5}/)?.[0] ?? '';
  expect(number).not.toBe('');
  await page.goto(`/labels/${number}`);
  await expect(page.locator('[data-region="main"]')).toContainText('2.00 kg');

  await signOut(page);
  await signIn(page, createUser('Bo'));
  await gotoExpecting(page, `/labels/${number}`, 404);
  await gotoExpecting(page, '/labels/P-nothing', 404);
});

test('a page that says what it shows shows that, under its labels, and no more', async ({ page }) => {
  await signIn(page, createUser('Cal'));
  const id = await tasked(page, 'Paint the gate');
  await page.goto(`/tasks/${id}/card`);
  await checkRegions(page);
  const main = page.locator('main');
  for (const label of ['Title', 'Due by', 'Status', 'Owner']) {
    await expect(main.getByText(label, { exact: true })).toHaveCount(1);
  }
  await expect(main.getByText('Paint the gate')).toHaveCount(1);
  await expect(main.getByText('Cal', { exact: true })).toHaveCount(1);
  for (const label of ['Priority', 'Budget', 'Done']) {
    await expect(main.getByText(label, { exact: true })).toHaveCount(0);
  }
  // The print layout has no menu to sign out by.
  await page.goto('/tasks');
  await signOut(page);
  await signIn(page, createUser('Dee'));
  await gotoExpecting(page, `/tasks/${id}/card`, 404);
});

/** A one-pixel PNG. */
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==',
  'base64',
);

test('a row’s page for anyone shows the files anyone may see, under itself', async ({ page }) => {
  await signIn(page, createUser('Nora', 'admin'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('The wash bay is open');
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  const id = new URL(page.url()).pathname.split('/').pop() ?? '';
  await page.getByLabel('A file to add to Picture').setInputFiles({
    name: 'bay.png',
    mimeType: 'image/png',
    buffer: PNG,
  });
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.locator('[data-slot="files"] img')).toHaveCount(1);
  await signOut(page);

  await page.goto(`/notices/${id}`);
  const image = page.locator('main [data-slot="files"] img');
  await expect(image).toHaveCount(1);
  const address = (await image.getAttribute('src')) ?? '';
  expect(address).toMatch(new RegExp(`^/notices/${id}/picture/[^/]+$`));
  await expect(page.getByLabel('A file to add to Picture')).toHaveCount(0);
  const given = await page.request.get(address);
  expect(given.status()).toBe(200);
  expect(given.headers()['content-type']).toContain('image/png');
  expect((await page.request.get(`/notices/${id}/picture/nothing.png`)).status()).toBe(404);
  expect((await page.request.get(`/notices/987654321/picture/nothing.png`)).status()).toBe(404);
  // The crud's own address still asks who reads it to sign in.
  const crud = await page.request.get(address.replace('/notices/', '/announcements/'), {
    maxRedirects: 0,
  });
  expect(crud.status()).toBe(302);
});

test('a list for anyone shows the public rows, and opens each on its page for anyone', async ({ page }) => {
  const { id, body } = await announced(page);
  await page.goto('/bulletin');
  await checkRegions(page);
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  const main = page.locator('main');
  await expect(main.locator(`a[href="/notices/${id}"]`)).toHaveCount(1);
  const html = await (await page.request.get('/bulletin')).text();
  expect(html).not.toContain('4321');
  expect(html).not.toContain(body);
  // A search reads the public text, the body too, which is not a column.
  const searched = await (await page.request.get(`/bulletin?search=${body}`)).text();
  expect(searched).toContain(`/notices/${id}"`);
});

test('an error under a page for anyone is drawn in its layout, and elsewhere as before', async ({ page }) => {
  const { id } = await announced(page);
  for (const path of [`/notices/${id}/picture/none.png`, `/notices/${id}/x/y`]) {
    await gotoExpecting(page, path, 404);
    await expect(page.getByRole('heading', { level: 1, name: '404' })).toBeVisible();
    await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  }
  await gotoExpecting(page, '/no-page-of-this-app', 404);
  await expect(page.locator('[data-region="nav"]')).toHaveCount(1);
});

test('a visitor asks about a row on its page for anyone, and is held to ten posts a minute', async ({ page }) => {
  const { id } = await announced(page);
  await page.goto(`/notices/${id}`);
  await page.getByRole('link', { name: 'Ask about it' }).click();
  await expect(page).toHaveURL(`/notices/${id}/ask-about-notice`);
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  await expect(page.locator('[data-region="main"]')).toContainText('The gate is mended');
  await checkRegions(page);
  await page.getByLabel('Name').fill('Iona');
  await page.getByLabel('Email').fill('iona@visitor.example');
  await page.getByLabel('Question').fill('Is it mended for good?');
  await page.getByRole('button', { name: 'Ask about it' }).click();
  await expect(page).toHaveURL(`/notices/${id}`);
  await expect(page.getByRole('status')).toContainText('Thank you. We will be in touch.');
  await gotoExpecting(page, '/notices/987654321/ask-about-notice', 404);
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  // A script that sends what the form carries is counted with the form's own post, by
  // address; one with no token is refused before it is counted.
  await page.goto(`/notices/${id}/ask-about-notice`);
  const form: Record<string, string> = { name: 'Bot', email: 'bot', question: 'x' };
  for (const hidden of await page.locator('form input[type="hidden"]').all()) {
    form[(await hidden.getAttribute('name')) ?? ''] = (await hidden.inputValue()) ?? '';
  }
  const statuses: number[] = [];
  for (let post = 0; post < 10; post += 1) {
    const answer = await page.request.post(`/notices/${id}/ask-about-notice`, { form, maxRedirects: 0 });
    statuses.push(answer.status());
  }
  expect(statuses.at(-1), statuses.join(' ')).toBe(429);
  expect(statuses.filter((status) => status === 429).length, statuses.join(' ')).toBeLessThan(10);
});
