/**
 * A page `make:page` wrote, under the guard and its region census: a guest
 * is sent to sign in, and a signed-in user reaches it from the nav.
 */

import { createUser, signIn, type User } from '../account';
import { checkRegions, expect, test } from '../guard';

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

test('a guest who asks for a page for users is sent to sign in', async ({ page }) => {
  await page.goto('/reports');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('a signed-in user reaches the page from the nav, after the cruds and before the account', async ({ page }) => {
  await signIn(page, ada);
  const nav = page.locator('[data-region="nav"]');
  await expect(nav.getByRole('link')).toHaveText(['Home', 'Notes', 'Tasks', 'Books', 'Loans', 'Open tasks', 'Reports', 'Account']);
  await nav.getByRole('link', { name: 'Reports' }).click();
  await expect(page).toHaveURL(/\/reports$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
  await expect(page).toHaveTitle(/Reports/);
  await checkRegions(page);
});
