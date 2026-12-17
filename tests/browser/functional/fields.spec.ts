/**
 * A field for some roles alone, `cost` of an announcement, which admins see:
 * who may not is sent no part of it, whatever they ask for, and what they
 * post leaves it as it was.
 */

import { randomBytes } from 'node:crypto';

import { createUser, signIn } from '../account';
import { expect, test, type Page } from '../guard';

/** Signs a new user of `role` in, in place of whoever was. */
async function as(page: Page, role?: string): Promise<void> {
  await page.context().clearCookies();
  await signIn(page, createUser('Nora', role));
}

/** Posts an announcement with a cost as an admin: its path, and the tag a list finds it by. */
async function posted(page: Page, cost: string): Promise<{ path: string; tag: string }> {
  const tag = randomBytes(6).toString('hex');
  await as(page, 'admin');
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('New gate');
  await page.getByLabel('Body').fill(tag);
  await page.getByLabel('Urgent').check();
  await page.getByLabel('Cost').fill(cost);
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  return { path: new URL(page.url()).pathname, tag };
}

/** The props the server sends for `path`, as text. */
async function sent(page: Page, path: string): Promise<string> {
  const answer = await page.request.get(path);
  expect(answer.status(), path).toBe(200);
  return answer.text();
}

test('who may see a field has it in the list, on the page and in the form', async ({ page }) => {
  const { path, tag } = await posted(page, '1250.75');
  await expect(page.locator('[data-field="cost"]')).toHaveText('$1,250.75');
  for (const list of ['/announcements', '/urgent-announcements']) {
    await page.goto(`${list}?search=${tag}&cost_from=1250&sort=cost`);
    await expect(page.getByRole('cell', { name: '$1,250.75' })).toBeVisible();
    await expect(page.getByLabel('Cost from')).toHaveValue('1250');
    expect(await sent(page, `${list}?search=${tag}`)).toContain('1250.75');
  }
  await page.goto(`${path}/edit`);
  await expect(page.getByLabel('Cost')).toHaveValue('1250.75');
});

test('who may not see a field is sent no part of it', async ({ page }) => {
  const { path, tag } = await posted(page, '1250.75');
  await as(page, 'editor');
  for (const list of ['/announcements', '/urgent-announcements']) {
    // A filter that would leave the row out, and an order by the field, change nothing.
    const asked = `${list}?search=${tag}&cost_from=9999&sort=cost`;
    await page.goto(asked);
    await expect(page.getByText('New gate')).toBeVisible();
    await expect(page.locator('main').getByText('Cost')).toHaveCount(0);
    const text = await sent(page, asked);
    expect(text).not.toContain('1250.75');
    expect(text).not.toMatch(/cost(_from|_to)?(&quot;|"):/);
  }
  for (const one of [path, `${path}/edit`]) {
    await page.goto(one);
    await expect(page.locator('main').getByText('Cost')).toHaveCount(0);
    expect(await sent(page, one)).not.toContain('1250.75');
  }
});

test('what is posted by who may not see a field leaves it as it was', async ({ page }) => {
  const { path } = await posted(page, '1250.75');
  const editor = createUser('Grace', 'editor');
  await page.context().clearCookies();
  await signIn(page, editor);
  await page.goto(`${path}/edit`);
  await page.getByLabel('Title').fill('Newer gate');
  // The form has no such control: one is put into it, as a forged post would have.
  await page.getByLabel('Title').evaluate((control) => {
    const forged = document.createElement('input');
    forged.name = 'cost';
    forged.value = '1';
    control.after(forged);
  });
  await page.getByRole('button', { name: 'Save announcement' }).click();
  await expect(page).toHaveURL(new RegExp(`${path}$`));
  await expect(page.getByText('Newer gate')).toBeVisible();

  await as(page, 'admin');
  await page.goto(path);
  await expect(page.locator('[data-field="cost"]')).toHaveText('$1,250.75');
});
