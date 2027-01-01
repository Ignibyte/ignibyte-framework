/**
 * A row kept as it is by its spec's `[[guard]]`: a task that is done is
 * neither deleted nor changed, its files neither, and the page says why. And an edit of a row
 * that is not there is a 404 before what was posted is read.
 */

import { createUser, signIn } from '../account';
import { expect, expectAnswer, test, type Page } from '../guard';

/** A PNG of one pixel. */
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==',
  'base64',
);

/** Adds a task, and gives its path. */
async function task(page: Page): Promise<string> {
  await signIn(page, createUser('Ada'));
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Order salt');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  return new URL(page.url()).pathname;
}

/** Marks the task at `path` done. */
async function finish(page: Page, path: string): Promise<void> {
  await page.goto(`${path}/edit`);
  await page.getByLabel('Status').selectOption('done');
  await page.getByRole('button', { name: 'Save task' }).click();
  await expect(page).toHaveURL(new RegExp(`${path}$`));
}

/** The button that deletes the row of the page. */
const remove = (page: Page) => page.locator('[data-slot="actions"]').getByRole('button', { name: 'Delete' });

test('a row that came to be kept after its page was opened is not deleted, and the page says why', async ({
  context,
  page,
}) => {
  const path = await task(page);
  const other = await context.newPage();
  await finish(other, path);

  // This page still says the task is to do.
  await expect(page.locator('[data-field="status"]')).toHaveText('Todo');
  await remove(page).click();
  await expect(page.getByRole('alert')).toHaveText('A task that is done is kept, for the record.');
  await other.goto(path);
  await expect(other.locator('[data-field="title"]')).toHaveText('Order salt');
});

test('a row its guard lets go is deleted', async ({ page }) => {
  await task(page);
  await remove(page).click();
  await expect(page).toHaveURL(/\/tasks$/);
  await expect(page.locator('[data-region="main"]')).not.toContainText('Order salt');
});

test('a row kept from edits is not changed, and the form says why', async ({ page }) => {
  const path = await task(page);
  await finish(page, path);
  await page.goto(`${path}/edit`);
  await page.getByLabel('Title').fill('Order sugar');
  await page.getByRole('button', { name: 'Save task' }).click();
  await expect(page.locator('#field-status-error')).toContainText('A task that is done is not changed.');
  await page.goto(path);
  await expect(page.locator('[data-field="title"]')).toHaveText('Order salt');
});

test('a row kept from edits keeps its files as they are, and its page says why', async ({ context, page }) => {
  const path = await task(page);
  const files = page.locator('[data-field="attachments"]');
  await page.getByLabel('A file to add to Attachments').setInputFiles({ name: 'a.png', mimeType: 'image/png', buffer: PNG });
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(files.getByRole('img')).toHaveCount(1);
  const address = (await files.locator('li > a').getAttribute('href')) ?? '';
  const other = await context.newPage();
  await finish(other, path);

  // This page still offers to remove the file.
  await files.getByRole('button', { name: 'Remove' }).click();
  await expect(files.getByRole('alert')).toHaveText('A task that is done is not changed.');
  await expect(files.getByRole('img')).toHaveCount(1);
  await expect(files.locator('form')).toHaveCount(0);

  const token = await page.locator('input[name="_token"]').first().inputValue();
  const added = await page.request.post(`${path}/attachments`, {
    multipart: { _token: token, attachments: { name: 'b.png', mimeType: 'image/png', buffer: PNG } },
    maxRedirects: 0,
  });
  expect(added.status()).toBe(302);
  await page.goto(path);
  await expect(files.getByRole('alert')).toHaveText('A task that is done is not changed.');
  await expect(files.getByRole('img')).toHaveCount(1);
  expect((await page.request.get(address)).status()).toBe(200);
});

test('an edit of a row that is gone is a 404, whether its values are right or wrong', async ({ context, page }) => {
  const path = await task(page);
  for (const title of ['Order sugar', '']) {
    const other = await context.newPage();
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill('Another');
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
    const gone = new URL(page.url()).pathname;
    await other.goto(`${gone}/edit`);
    await remove(page).click();
    await expect(page).toHaveURL(/\/tasks$/);
    await other.getByLabel('Title').fill(title);
    expectAnswer(`${gone}/edit`, 404);
    const [answer] = await Promise.all([
      other.waitForResponse((response) => response.request().method() === 'POST'),
      other.getByRole('button', { name: 'Save task' }).click(),
    ]);
    expect(answer.status(), `a title of "${title}"`).toBe(404);
    await other.close();
  }
  await page.goto(path);
  await expect(page.locator('[data-field="title"]')).toHaveText('Order salt');
});
