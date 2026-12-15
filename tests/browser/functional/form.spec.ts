/**
 * A page `make:form` wrote, in a layout `make:layout` made, with a component
 * `make:component` made: anyone may post it, and a post that breaks a rule
 * is answered at the field.
 */

import { checkRegions, expect, test } from '../guard';

test('a guest posts the form, and a value that breaks a rule is named at its field', async ({ page }) => {
  await page.goto('/feedback');
  await expect(page.getByRole('heading', { level: 1, name: 'Feedback' })).toBeVisible();
  await expect(page.locator('[data-region="aside"] [data-slot="callout"]')).toHaveText('Someone reads every message.');
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  await checkRegions(page);

  await expect(page.getByLabel('Topic')).toHaveValue('question');
  await page.getByLabel('Email').fill('ada@example.com');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByLabel('Message')).toHaveAccessibleDescription('The message field is required.');
  await expect(page).toHaveURL(/\/feedback$/);

  await page.getByLabel('Message').fill('It works.');
  await page.getByLabel('Seen at').fill('2027-01-15T09:30');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page).toHaveURL(/:\d+\/$/);
});
