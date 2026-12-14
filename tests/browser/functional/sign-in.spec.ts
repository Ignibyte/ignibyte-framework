/**
 * The shell's sign-in, under the guard and its region census: a guest is
 * sent to sign in, a wrong password is refused at the email field, and a
 * signed-in user sees their name in the layout's header until they sign
 * out.
 */

import { createUser, runCreate, signIn, submitSignIn, type User } from '../account';
import { checkRegions, expect, test } from '../guard';

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

test('a guest who asks for the account page is sent to sign in', async ({ page }) => {
  await page.goto('/account');
  await expect(page).toHaveURL(/\/sign-in$/);
  await expect(page.getByRole('heading', { level: 1, name: 'Sign in' })).toBeVisible();
  await expect(page).toHaveTitle(/Sign in/);
  await expect(page.locator('[data-region="header"]').getByRole('link', { name: 'Sign in' })).toBeVisible();
});

test('a wrong password is refused at the email field, and starts no session', async ({ page }) => {
  await submitSignIn(page, ada.email, `${ada.password}-wrong`);
  const email = page.getByLabel('Email');
  await expect(email).toHaveAttribute('aria-invalid', 'true');
  const described = await email.getAttribute('aria-describedby');
  expect(described, "the email field's aria-describedby").toBe('field-email-error');
  await expect(page.locator(`#${described}`)).toHaveText('These credentials do not match our records.');
  await expect(email).toHaveAccessibleDescription('These credentials do not match our records.');
  // The password field carries no error of its own.
  await expect(page.getByLabel('Password')).not.toHaveAttribute('aria-invalid');
  await checkRegions(page);
  await page.goto('/account');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('a signed-in user sees their name in the header, and signs out', async ({ page }) => {
  await signIn(page, ada);
  await expect(page.getByRole('heading', { level: 1, name: 'Account' })).toBeVisible();
  await expect(page).toHaveTitle(/Account/);
  const header = page.locator('[data-region="header"]');
  await expect(header).toContainText('Ada');
  await expect(page.locator('[data-region="main"]')).toContainText(ada.email);
  await expect(page.locator('[data-region="nav"]').getByRole('link', { name: 'Account' })).toBeVisible();
  // A signed-in user has no use for the sign-in page.
  await page.goto('/sign-in');
  await expect(page).toHaveURL(/\/account$/);
  await checkRegions(page);
  await header.getByRole('button', { name: 'Sign out' }).click();
  await expect(page).toHaveURL(/\/sign-in$/);
  await page.goto('/account');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('user:create refuses an email that has an account', () => {
  const again = runCreate(ada);
  expect(again.status, 'the exit status of a second user:create').toBe(1);
  expect(again.stderr + again.stdout).toContain(`\`${ada.email}\` already has an account.`);
});
