/**
 * A write whose session is gone: the page says so, and what was typed is left
 * until its user says otherwise.
 */

import { createUser, openUserMenu, signIn, type User } from '../account';
import { expect, expectAnswer, test } from '../guard';

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

test('a sign-in whose session is gone is answered as any other', async ({ page, context }) => {
  await page.goto('/sign-in');
  await page.getByLabel('Email').fill(ada.email);
  await page.getByLabel('Password').fill('not-it');
  // The browser says the form is of the same origin, which the app takes for
  // the token of the session that is gone.
  await context.clearCookies();
  await page.getByRole('main').getByRole('button', { name: 'Sign in' }).click();
  await expect(page.getByRole('alert')).toContainText('These credentials do not match our records.');
  await expect(page.getByLabel('Email')).toHaveValue(ada.email);
});

test('a write of a user who is signed out elsewhere asks before it leaves the page', async ({ page, context }) => {
  await signIn(page, ada);
  await context.clearCookies();
  const asked: string[] = [];
  page.on('dialog', (dialog) => {
    asked.push(dialog.message());
    void dialog.dismiss();
  });
  expectAnswer('/sign-out', 419);
  await openUserMenu(page);
  await page.getByRole('button', { name: 'Sign out' }).click();
  await expect.poll(() => asked).toEqual(['This page has expired. Reload it to continue?']);
  await expect(page).toHaveURL(/\/account$/);
  await expect(page.locator('[data-region="main"]')).toContainText(ada.email);
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  test('the page says the session is over, and that nothing was saved', async ({ page, context }) => {
    await signIn(page, ada);
    await context.clearCookies();
    expectAnswer('/sign-out', 419);
    await openUserMenu(page);
    await page.getByRole('button', { name: 'Sign out' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'This page has expired' })).toBeVisible();
    await expect(page.locator('main')).toContainText('nothing was saved');
    await expect(page.getByRole('link', { name: 'Sign in' })).toHaveAttribute('href', '/sign-in');
  });
});
