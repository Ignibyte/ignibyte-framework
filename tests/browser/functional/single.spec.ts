/**
 * The trial's `Setting`, one row alone: a page and a form at `/settings`, read
 * by every signed-in user and written by admins. No test here writes it, as
 * every test shares it; the scenarios do. A stale save names what changed, shown
 * here on a task, a row of the user's own.
 */

import { createUser, signIn } from '../account';
import { expect, expectAnswer, gotoExpecting, test } from '../guard';

test('every signed-in user reads the one row, and an admin alone has its form', async ({ page, browser }) => {
  await signIn(page, createUser('Ada', 'admin'));
  await page.goto('/settings');
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
  await expect(page.locator('[data-field="name"]')).toHaveText('Ignibyte Trial');
  await expect(page.locator('[data-slot="detail-actions"]').getByRole('link', { name: 'Edit' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Delete' })).toHaveCount(0);
  await page.locator('[data-slot="detail-actions"]').getByRole('link', { name: 'Edit' }).click();
  await expect(page).toHaveURL(/\/settings\/edit$/);
  await expect(page.getByLabel('Name')).toHaveValue('Ignibyte Trial');

  const editor = await (await browser.newContext()).newPage();
  await signIn(editor, createUser('Ed', 'editor'));
  await editor.goto('/settings');
  await expect(editor.locator('[data-field="name"]')).toHaveText('Ignibyte Trial');
  await expect(editor.locator('[data-slot="detail-actions"]').getByRole('link', { name: 'Edit' })).toHaveCount(0);
  await gotoExpecting(editor, '/settings/edit', 403);
  for (const path of ['/settings/create', '/settings/1', '/settings/1/edit']) {
    await gotoExpecting(editor, path, 404);
  }
  expect((await editor.request.delete('/settings')).status()).toBe(405);
});

test('a stale save names each field that changed, and no other', async ({ page, context }) => {
  await signIn(page, createUser('Tom'));
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Order salt');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  const edit = `${new URL(page.url()).pathname}/edit`;
  const second = await context.newPage();
  for (const one of [page, second]) await one.goto(edit);
  await second.getByLabel('Title').fill('Order more salt');
  await second.getByRole('button', { name: 'Save task' }).click();
  await expect(second).toHaveURL(/\/tasks\/\d+$/);
  expectAnswer(edit, 409);
  await page.getByLabel('Budget').fill('12');
  await page.getByRole('button', { name: 'Save task' }).click();
  const stale = page.locator('[data-slot="stale"]');
  await expect(stale).toBeFocused();
  await expect(stale).toContainText('Changed: Title.');
  await expect(page.getByLabel('Title')).toHaveValue('Order more salt');
  await expect(page.getByText('Changed since you opened the form.')).toHaveCount(1);
});
