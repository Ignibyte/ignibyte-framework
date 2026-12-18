/**
 * Messages: what a handler says with its redirect is shown once, under the page's
 * heading and in its tone, with Tessera and without; and a write no answer came
 * back to is said in the same place, with no other change to the page.
 */

import { createUser, signIn } from '../account';
import { expect, takeConsoleErrors, test, type Page } from '../guard';

/** Where a page's messages stand. */
const said = (page: Page) => page.locator('[data-messages]');

/** Makes a task titled `title`, from its form, and leaves its page open. */
async function addTask(page: Page, title: string): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByRole('button', { name: 'Create' }).click();
  await expect(page.locator('[data-field="title"]')).toHaveText(title);
}

test('a message said with a redirect is shown once, as a status', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await addTask(page, 'Said once');
  await expect(said(page).getByRole('status')).toHaveText('Added.');

  await page.getByRole('link', { name: 'Edit' }).click();
  await page.getByLabel('Title').fill('Said twice');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(said(page).getByRole('status')).toHaveText('Saved.');

  await page.reload();
  await expect(page.locator('[data-field="title"]')).toHaveText('Said twice');
  await expect(said(page)).toBeEmpty();
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  test('a message is shown on the page the redirect leads to', async ({ page }) => {
    await signIn(page, createUser('Ben'));
    await addTask(page, 'Said with no script');
    await expect(said(page).getByRole('status')).toHaveText('Added.');
  });
});

test('a write no answer came back to is said as a warning, and the form keeps what was typed', async ({
  page,
}) => {
  await signIn(page, createUser('Cy'));
  await addTask(page, 'Not answered');
  await page.getByRole('link', { name: 'Edit' }).click();
  await page.getByLabel('Title').fill('Maybe saved');
  await page.route('**/tasks/*/edit', (route) =>
    route.request().method() === 'POST' ? route.abort() : route.fallback(),
  );
  await page.getByRole('button', { name: 'Save' }).click();

  await expect(said(page).getByRole('alert')).toHaveText(
    'No answer came back, so it may have been saved. Look before you send it again.',
  );
  await expect(page.getByLabel('Title')).toHaveValue('Maybe saved');
  expectOnly(takeConsoleErrors(), ['net::ERR_FAILED', 'TransportError']);
});

/** Holds that each error the page reported is one of those a request cut off makes. */
function expectOnly(errors: string[], expected: string[]): void {
  const others = errors.filter((error) => !expected.some((text) => error.includes(text)));
  expect(others, 'errors other than those of a request cut off').toEqual([]);
}
