/**
 * The pages recipes wrote: who reaches each and from where, a page in a layout
 * of the app's own, and a block on the pages its spec names.
 */

import { createUser, signIn } from '../account';
import { checkRegions, expect, gotoExpecting, test } from '../guard';

test('a guest who asks for a page for users is sent to sign in, and then to the page', async ({ page }) => {
  const ada = createUser('Ada');
  await page.goto('/reports');
  await expect(page).toHaveURL(/\/sign-in$/);
  await page.getByLabel('Email').fill(ada.email);
  await page.getByLabel('Password').fill(ada.password);
  await page.getByRole('main').getByRole('button', { name: 'Sign in' }).click();
  await expect(page).toHaveURL(/\/reports$/);
});

for (const { role, links, upkeep } of [
  { role: undefined, links: ['Home', 'Announcements', 'Notes', 'Parcels', 'Settings', 'Tasks', 'Dashboard', 'Inbox', 'Books', 'Loans', 'Open tasks', 'Reports'], upkeep: 403 },
  { role: 'editor', links: ['Home', 'Announcements', 'Notes', 'Parcels', 'Settings', 'Tasks', 'Dashboard', 'Handover', 'Urgent announcements', 'Inbox', 'Books', 'Loans', 'Open tasks', 'Reports'], upkeep: 403 },
  { role: 'admin', links: ['Home', 'Announcements', 'Notes', 'Parcels', 'Settings', 'Tasks', 'Dashboard', 'Upkeep', 'Urgent announcements', 'Inbox', 'Books', 'Loans', 'Open tasks', 'Reports', 'Staff'], upkeep: 200 },
]) {
  test(`the nav of ${role ?? 'a user with no role'} leads where they may go and nowhere else`, async ({ page }) => {
    await signIn(page, createUser('Ada', role));
    const nav = page.locator('[data-region="nav"]');
    await expect(nav.getByRole('link').filter({ hasNotText: 'Ignibyte Trial' })).toHaveText(links);
    await expect(nav.getByRole('list', { name: 'Insight' }).getByRole('link')).toHaveText(['Open tasks', 'Reports']);
    await gotoExpecting(page, '/upkeep', upkeep);
    await checkRegions(page);
  });
}

test('a page is reached from the nav, which then says it is open', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const nav = page.locator('[data-region="nav"]');
  await nav.getByRole('link', { name: 'Reports' }).click();
  await expect(page).toHaveURL(/\/reports$/);
  await expect(page).toHaveTitle(/^Reports/);
  await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
  await expect(nav.locator('[aria-current="page"]')).toHaveText('Reports');
  await checkRegions(page);
});

test('a visit to a page of another layout draws it whole, and Back the first again', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('link', { name: 'How it works' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'How it works' })).toBeVisible();
  await expect(page.locator('meta[name="tessera-layout"]')).toHaveAttribute('content', 'focus-guest');
  await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
  await checkRegions(page);
  await page.goBack();
  await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
  await expect(page.locator('[data-region="nav"]')).toHaveCount(1);
  await checkRegions(page);
});

test('a block is on the pages its spec names and on no other', async ({ page }) => {
  const says = page.getByText('what is written may be gone tomorrow');
  await page.goto('/guide');
  await expect(says).toBeVisible();
  await signIn(page, createUser('Ada'));
  await expect(says).toHaveCount(0);
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Reports' }).click();
  await expect(says).toBeVisible();
});
