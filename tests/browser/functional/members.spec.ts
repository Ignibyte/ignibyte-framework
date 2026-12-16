/**
 * The page `make:members` wrote: an admin adds a person, who signs in with
 * what was typed and has the role chosen; what is refused is refused at its
 * field; and nothing of a user but the columns reaches the browser.
 */

import { randomBytes } from 'node:crypto';

import { createUser, signIn, signOut, type User } from '../account';
import { expect, gotoExpecting, test, type Page } from '../guard';

/** Someone with no account yet. */
function person(name: string): User {
  const tag = randomBytes(6).toString('hex');
  return { name, email: `${name.toLowerCase()}-${tag}@example.com`, password: randomBytes(12).toString('hex') };
}

/** The form that adds someone. */
const form = (page: Page) => page.locator('[data-slot="form-view"]');

/** Fills the form with `user` and `role`, and sends it. */
async function add(page: Page, user: User, role: string): Promise<void> {
  await form(page).getByLabel('Name').fill(user.name);
  await form(page).getByLabel('Email').fill(user.email);
  await form(page).getByLabel('Password').fill(user.password);
  await form(page).getByLabel('Role').selectOption({ label: role });
  await form(page).getByRole('button', { name: 'Add' }).click();
}

test.beforeEach(async ({ page }) => {
  await signIn(page, createUser('Vera', 'admin'));
  await page.goto('/staff');
});

test('a person added signs in, and has the role they were given', async ({ page }) => {
  const grace = person('Grace');
  await add(page, grace, 'Editor');
  const row = page.getByRole('row').filter({ hasText: grace.email });
  await expect(row.getByRole('cell')).toHaveText(['Grace', grace.email, 'Editor']);
  for (const label of ['Name', 'Email', 'Password', 'Role']) {
    await expect(form(page).getByLabel(label)).toHaveValue('');
  }

  await signOut(page, 'Vera');
  await signIn(page, grace);
  await expect(page.locator('[data-region="header"]').getByRole('button', { name: 'Grace' })).toHaveText('GraceEditor');
  await gotoExpecting(page, '/staff', 403);
});

test('an email with an account is refused at its field, however it is written', async ({ page }) => {
  const grace = createUser('Grace');
  const typed = { ...grace, email: grace.email.toUpperCase() };
  await add(page, typed, 'Editor');
  await expect(page.locator('#field-email-error')).toHaveText('This email has an account already.');
  await expect(form(page).getByLabel('Name')).toHaveValue('Grace');
  await page.goto(`/staff?search=${grace.email}`);
  await expect(page.getByRole('row')).toHaveCount(2);
});

test('each field says what is wrong with it, and no one is added', async ({ page }) => {
  const ada = person('Ada');
  await add(page, { ...ada, password: 'short' }, 'Admin');
  await expect(page.locator('#field-password-error')).toBeVisible();
  await page.goto(`/staff?search=${ada.email}`);
  await expect(page.getByText(/^Nothing matches/)).toBeVisible();
  await form(page).getByRole('button', { name: 'Add' }).click();
  for (const name of ['name', 'email', 'password', 'role']) {
    await expect(page.locator(`#field-${name}-error`)).toBeVisible();
  }
});

test('the browser is sent the columns of a user and nothing else', async ({ page }) => {
  const grace = createUser('Grace', 'editor');
  await page.goto(`/staff?search=${grace.email}`);
  const sent = await page.evaluate(async () => {
    const answer = await fetch(window.location.href, { headers: { Accept: 'text/html' } });
    return answer.text();
  });
  expect(sent).toContain(grace.email);
  expect(sent).not.toContain('remember_token');
  expect(sent).not.toMatch(/\$2[aby]\$/);
  expect(sent).not.toContain('email_verified_at');
});

test('the list is narrowed to a role, by the names the app has', async ({ page }) => {
  const filter = page.getByRole('combobox', { name: 'Role' }).first();
  await expect(filter.getByRole('option')).toHaveText(['Role: any', 'Admin', 'Editor']);
  await filter.selectOption({ label: 'Editor' });
  await expect(page).toHaveURL(/role=editor/);
  await expect(page.getByRole('row').nth(1)).toContainText('Editor');
  await expect(page.getByRole('cell', { name: 'Admin', exact: true })).toHaveCount(0);
});
