/**
 * A crud in a browser that runs no script: a note is refused, written, found,
 * edited and deleted, and an edit of one that changed is not written.
 */

import { createUser, signIn } from '../account';
import { expect, expectAnswer, test } from '../guard';

test.use({ javaScriptEnabled: false });

test('a note is written, refused, edited and deleted', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/notes/create');
  await page.getByLabel('Body').fill('Eggs and bread');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page.getByLabel('Title')).toHaveAccessibleDescription('The title field is required.');
  await expect(page.getByLabel('Body')).toHaveValue('Eggs and bread');

  await page.getByLabel('Title').fill('Groceries');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);

  await page.goto('/notes');
  await page.getByRole('searchbox', { name: 'Search' }).fill('bread');
  await page.getByRole('button', { name: 'Search' }).click();
  await page.getByRole('link', { name: 'Groceries' }).click();
  await page.getByRole('link', { name: 'Edit' }).click();
  await page.getByLabel('Title').fill('Shopping');
  await page.getByRole('button', { name: 'Save note' }).click();
  await expect(page.locator('[data-field="title"]')).toHaveText('Shopping');

  await page.getByRole('button', { name: 'Delete' }).click();
  await expect(page).toHaveURL(/\/notes$/);
  await expect(page.locator('[data-region="main"]')).toContainText('You have no notes yet.');
});

test('an edit of a note that changed is not written, and the form shows it as it is', async ({ page, context }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/notes/create');
  await page.getByLabel('Title').fill('Draft');
  await page.getByLabel('Body').fill('One');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  const edit = `${new URL(page.url()).pathname}/edit`;
  const second = await context.newPage();
  await page.goto(edit);
  await second.goto(edit);
  await page.getByLabel('Title').fill('Saved first');
  await page.getByRole('button', { name: 'Save note' }).click();
  await expect(page.locator('[data-field="title"]')).toHaveText('Saved first');

  await second.getByLabel('Title').fill('Saved second');
  const answered = second.waitForResponse((response) => response.request().method() === 'POST');
  expectAnswer(edit, 409);
  await second.getByRole('button', { name: 'Save note' }).click();
  expect((await answered).status()).toBe(409);
  await expect(second.getByText('This was changed after you opened the form')).toBeVisible();
  await expect(second.getByLabel('Title')).toHaveValue('Saved first');
});
