/**
 * The shell's sign-in, under the guard and its region census: a guest is
 * sent to sign in, a wrong password is refused at the email field, and a
 * signed-in user sees their name in the layout's header until they sign
 * out. The last of them are the same with no script.
 */

import { createUser, openUserMenu, runCreate, signIn, signOut, submitSignIn, type User } from '../account';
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
  // What was typed is kept, and the summary of the errors has the focus.
  await expect(email).toHaveValue(ada.email);
  await expect(page.getByRole('alert')).toBeFocused();
  await expect(page.getByRole('alert')).toContainText('These credentials do not match our records.');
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
  await openUserMenu(page);
  await expect(header.getByRole('link', { name: 'Account' })).toHaveAttribute('href', '/account');
  // A signed-in user has no use for the sign-in page.
  await page.goto('/sign-in');
  await expect(page).toHaveURL(/\/account$/);
  await checkRegions(page);
  await signOut(page);
  await page.goto('/account');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('user:create refuses an email that has an account', () => {
  const again = runCreate(ada);
  expect(again.status, 'the exit status of a second user:create').toBe(1);
  expect(again.stderr + again.stdout).toContain(`\`${ada.email}\` already has an account.`);
});

test('a sixth attempt in a minute is refused, the right password with it', async ({ page }) => {
  const user = createUser('Tess');
  for (let attempt = 0; attempt < 5; attempt += 1) {
    await submitSignIn(page, user.email, 'not-it');
    await expect(page.locator('#field-email-error')).toHaveText('These credentials do not match our records.');
  }
  await submitSignIn(page, user.email, user.password);
  await expect(page.locator('#field-email-error')).toContainText('Too many login attempts. Please try again in');
  await page.goto('/account');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('after signing out, Back shows nothing of the user', async ({ page }) => {
  await signIn(page, ada);
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Home' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
  await signOut(page);
  // Back is the home page, which a guest may open, and then the account, which asks for a sign-in. (Tessera
  // leaves the address of a step back as it was.)
  await page.goBack();
  await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
  await expect(page.locator('body')).not.toContainText(ada.name);
  await page.goBack();
  await expect(page.getByRole('heading', { level: 1, name: 'Sign in' })).toBeVisible();
  await expect(page.locator('body')).not.toContainText(ada.name);
});

test('user:create refuses what the sign-in form would not take', () => {
  const refused = runCreate({ name: 'Nobody', email: 'nobody', password: 'x' });
  expect(refused.status, 'the exit status').toBe(1);
  expect(refused.stderr + refused.stdout).toContain('`nobody` is no email address.');
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  test('a wrong password is refused at its field, and what was typed is kept', async ({ page }) => {
    await submitSignIn(page, ada.email, `${ada.password}-wrong`);
    await expect(page.locator('#field-email-error')).toHaveText('These credentials do not match our records.');
    await expect(page.getByLabel('Email')).toHaveValue(ada.email);
    await expect(page.getByRole('alert')).toBeVisible();
  });

  test('a user signs in and out, and Back shows nothing of them', async ({ page }) => {
    await signIn(page, ada);
    await expect(page.locator('[data-region="main"]')).toContainText(ada.email);
    await signOut(page);
    await page.goBack();
    await expect(page.locator('body')).not.toContainText(ada.name);
  });
});
