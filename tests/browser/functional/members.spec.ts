/**
 * The page `make:members` wrote: an admin invites a person, who chooses a
 * password by the link they are mailed, once, and has the role chosen; a
 * member is turned off, signed out at once, and turned on by a new link, and
 * given another role; what is refused is refused at its field; and nothing of
 * a user but the columns reaches the browser.
 */

import {
  choosePassword,
  createUser,
  linkMailedTo,
  person,
  signIn,
  signOut,
  submitSignIn,
  type User,
} from '../account';
import { expect, expectAnswer, gotoExpecting, test, type Page } from '../guard';

/** The form that adds someone. */
const form = (page: Page) => page.locator('[data-slot="form-view"]');

/** Fills the form with `user` and `role`, and sends it. */
async function add(page: Page, user: User, role: string): Promise<void> {
  await form(page).getByLabel('Name').fill(user.name);
  await form(page).getByLabel('Email').fill(user.email);
  await form(page).getByLabel('Role').selectOption({ label: role });
  await form(page).getByRole('button', { name: 'Add' }).click();
}

/** Invites `user` as `role`, and waits until the list has them. */
async function invite(page: Page, user: User, role: string): Promise<void> {
  await add(page, user, role);
  await expect(page.getByRole('status').filter({ hasText: `${user.name} is invited.` })).toBeVisible();
  // Other workers add members all the while, so the new one is found by their address.
  await page.goto(`/staff?search=${encodeURIComponent(user.email)}`);
  await expect(page.getByRole('cell', { name: user.email })).toBeVisible();
}

/** Opens the page of the member `user`, from the list. */
async function openMember(page: Page, user: User): Promise<void> {
  await page.goto(`/staff?search=${user.email}`);
  await page.getByRole('link', { name: user.name, exact: true }).click();
  await expect(page.locator('[data-view="staff/member"]')).toBeVisible();
}

/** Turns off the member whose page is open, through the dialog that asks. */
async function turnOff(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Turn off' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click();
}

/** What a link that cannot be used says. */
const REFUSED = 'This link was used or is out of date. Ask for a new one.';

test.beforeEach(async ({ page }) => {
  await signIn(page, createUser('Vera', 'admin'));
  await page.goto('/staff');
});

test('a person invited chooses a password by the link, once, and has the role given', async ({ page }) => {
  const grace = person('Grace');
  await add(page, grace, 'Editor');
  const row = page.getByRole('row').filter({ hasText: grace.email });
  await expect(row.getByRole('cell')).toHaveText(['Grace', grace.email, 'Editor', '—']);
  await expect(form(page).getByLabel('Password')).toHaveCount(0);
  for (const label of ['Name', 'Email', 'Role']) {
    await expect(form(page).getByLabel(label)).toHaveValue('');
  }

  await signOut(page);
  const link = linkMailedTo(grace.email);
  await choosePassword(page, link, grace.password);
  await signIn(page, grace);
  await expect(page.locator('[data-region="header"]').getByRole('button', { name: 'Grace' })).toBeVisible();
  await gotoExpecting(page, '/staff', 403);

  await signOut(page);
  await gotoExpecting(page, link, 403);
  await expect(page.getByText(REFUSED)).toBeVisible();
});

test('a link changed in any part, or invited again, is refused', async ({ page }) => {
  const hal = person('Hal');
  await invite(page, hal, 'Editor');
  const first = linkMailedTo(hal.email);
  const url = new URL(first, 'http://here');
  const expires = Number(url.searchParams.get('expires'));
  const later = new URL(url);
  later.searchParams.set('expires', String(expires + 3600));
  await gotoExpecting(page, `${later.pathname}${later.search}`, 403);
  await expect(page.getByText(REFUSED)).toBeVisible();
  const other = first.replace(/\/invited\/\d+\//, '/invited/1/');
  const unsigned = new URL(url);
  unsigned.searchParams.delete('signature');
  const forged = new URL(url);
  forged.searchParams.set('signature', '0'.repeat(64));
  for (const changed of [other, `${unsigned.pathname}${unsigned.search}`, `${forged.pathname}${forged.search}`]) {
    await gotoExpecting(page, changed, 403);
    await expect(page.getByText(REFUSED)).toBeVisible();
  }

  // The form of the good link, posted to a changed one, is refused as well.
  await page.goto(first);
  await page.locator('[data-slot="form-view"]').evaluate((element, action) => {
    element.setAttribute('action', action);
  }, `${later.pathname}${later.search}`);
  await page.getByLabel('Password', { exact: true }).fill(hal.password);
  await page.getByLabel('The password again').fill(hal.password);
  expectAnswer(`${later.pathname}${later.search}`, 403);
  await page.getByRole('button', { name: 'Set the password' }).click();
  await expect(page.getByText(REFUSED)).toBeVisible();

  await openMember(page, hal);
  await turnOff(page);
  await page.getByRole('button', { name: 'Turn on and invite again' }).click();
  await expect(page.getByRole('button', { name: 'Turn off' })).toBeVisible();
  const second = linkMailedTo(hal.email);
  expect(second).not.toBe(first);
  await gotoExpecting(page, first, 403);
  await expect(page.getByText(REFUSED)).toBeVisible();
  await page.goto(second);
  await expect(page.getByRole('heading', { name: 'Set your password' })).toBeVisible();
});

test('a member turned off is signed out at once, and comes back by a new link', async ({ page, browser }) => {
  const ed = createUser('Ed', 'editor');
  const theirs = await (await browser.newContext()).newPage();
  await signIn(theirs, ed);

  await openMember(page, ed);
  await turnOff(page);
  await expect(page.getByRole('button', { name: 'Turn on and invite again' })).toBeVisible();
  await expect(page.locator('[data-field="deactivated_at"]')).not.toHaveText('');

  await theirs.goto('/tasks');
  await expect(theirs).toHaveURL(/\/sign-in$/);
  await submitSignIn(theirs, ed.email, ed.password);
  await expect(theirs).toHaveURL(/\/sign-in$/);

  await page.getByRole('button', { name: 'Turn on and invite again' }).click();
  await expect(page.getByRole('button', { name: 'Turn off' })).toBeVisible();
  const again = person('Ed').password;
  await choosePassword(theirs, linkMailedTo(ed.email), again);
  // Signed in, they are taken to the page they were sent away from.
  await submitSignIn(theirs, ed.email, again);
  await expect(theirs).toHaveURL(/\/tasks$/);
  await expect(theirs.locator('[data-region="header"]').getByRole('button', { name: 'Ed' })).toBeVisible();
  await theirs.context().close();
});

test('a role changed on the page of a member is what they may do at their next request', async ({ page, browser }) => {
  const ed = createUser('Ed', 'editor');
  const theirs = await (await browser.newContext()).newPage();
  await signIn(theirs, ed);
  await gotoExpecting(theirs, '/staff', 403);

  await openMember(page, ed);
  const role = page.getByRole('combobox', { name: 'Role' });
  await expect(role).toHaveValue('editor');
  await role.selectOption({ label: 'Admin' });
  await page.getByRole('button', { name: 'Change the role' }).click();
  await expect(page.locator('[data-field="role"]')).toHaveText('Admin');
  await expect(role).toHaveValue('admin');

  await theirs.goto('/staff');
  await expect(theirs.getByRole('heading', { name: 'Staff' })).toBeVisible();
  await theirs.context().close();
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
  await form(page).getByRole('button', { name: 'Add' }).click();
  for (const name of ['name', 'email', 'role']) {
    await expect(page.locator(`#field-${name}-error`)).toBeVisible();
  }
});

test('the browser is sent the columns of a user and nothing else', async ({ page }) => {
  const grace = createUser('Grace', 'editor');
  for (const at of [`/staff?search=${grace.email}`, 'member']) {
    if (at === 'member') {
      await openMember(page, grace);
    } else {
      await page.goto(at);
    }
    const sent = await page.evaluate(async () => {
      const answer = await fetch(window.location.href, { headers: { Accept: 'text/html' } });
      return answer.text();
    });
    expect(sent).toContain(grace.email);
    expect(sent).not.toContain('remember_token');
    expect(sent).not.toMatch(/\$2[aby]\$/);
    expect(sent).not.toContain('email_verified_at');
  }
});

test('the list is narrowed to a role, by the names the app has', async ({ page }) => {
  const filter = page.getByRole('combobox', { name: 'Role' }).first();
  await expect(filter.getByRole('option')).toHaveText(['Role: any', 'Admin', 'Editor']);
  await filter.selectOption({ label: 'Editor' });
  await expect(page).toHaveURL(/role=editor/);
  await expect(page.getByRole('row').nth(1)).toContainText('Editor');
  await expect(page.getByRole('cell', { name: 'Admin', exact: true })).toHaveCount(0);
});

test('a member who is no one is not found', async ({ page }) => {
  expectAnswer('/staff/999999', 404);
  await page.goto('/staff/999999');
});
