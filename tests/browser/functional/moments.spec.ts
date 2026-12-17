/**
 * A moment: typed and shown in the browser's zone, which the suite sets to
 * `America/Chicago`, and posted in UTC. One the form keeps after a refusal is
 * the one that was typed.
 */

import { expect, test } from '../guard';

test('a moment is posted in UTC, and is as it was typed when the form is refused', async ({ page }) => {
  await page.goto('/feedback');
  const typed = page.getByLabel('Seen at');
  await expect(typed).toHaveAttribute('type', 'datetime-local');
  await typed.fill('2027-07-15T09:30');

  const posting = page.waitForRequest((request) => request.method() === 'POST');
  await page.getByRole('button', { name: 'Send' }).click();
  // Chicago is five hours behind in July.
  expect(new URLSearchParams((await posting).postData() ?? '').getAll('seen_at')).toEqual(['2027-07-15T14:30:00.000Z']);
  await expect(page.locator('[data-error-summary]')).toBeFocused();
  await expect(typed).toHaveAttribute('type', 'datetime-local');
  await expect(typed).toHaveValue('2027-07-15T09:30');

  await page.getByLabel('Message').fill('It works.');
  const again = page.waitForRequest((request) => request.method() === 'POST');
  await page.getByRole('button', { name: 'Send' }).click();
  expect(new URLSearchParams((await again).postData() ?? '').getAll('seen_at')).toEqual(['2027-07-15T14:30:00.000Z']);
  await expect(page).toHaveURL(/:\d+\/$/);
});

test('a moment is shown in the browser\'s zone', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('#sample-list-view time').first()).toHaveText('2027-01-15 09:30');
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  test('a moment is typed and shown in UTC, and the form says so', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('#sample-list-view time').first()).toHaveText('2027-01-15 15:30 UTC');
    await page.goto('/feedback');
    await expect(page.getByLabel('Seen at')).toHaveAccessibleDescription(/^In UTC/);
    await page.getByLabel('Seen at').fill('2027-01-15T15:30:00Z');
    await page.getByRole('button', { name: 'Send' }).click();
    await expect(page.getByLabel('Seen at')).toHaveValue('2027-01-15T15:30:00Z');
    await page.getByLabel('Message').fill('It works.');
    await page.getByRole('button', { name: 'Send' }).click();
    await expect(page).toHaveURL(/:\d+\/$/);
  });
});
