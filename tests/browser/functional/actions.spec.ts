/**
 * An action writes over several entities, together or not at all: what its body
 * refuses, the same form sent twice, two who do it at once, and who may.
 */

import { createUser, signIn, signOut } from '../account';
import { expect, expectAnswer, test, type Page } from '../guard';

/** Signs `name` in, who adds a task, and gives its path. */
async function task(page: Page, name = 'Ada'): Promise<string> {
  await signIn(page, createUser(name));
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Order salt');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  return new URL(page.url()).pathname;
}

/** Signs a user in, who logs a parcel, and gives its path. */
async function parcel(page: Page): Promise<string> {
  await signIn(page, createUser('Ada'));
  await page.goto('/parcels/create');
  await page.getByLabel('Barcode').fill('1236');
  await page.getByLabel('Year').fill('2020');
  await page.getByLabel('Weight').fill('1.5');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page).toHaveURL(/\/parcels\/\d+$/);
  return new URL(page.url()).pathname;
}

/** The hidden fields of the form on `page` that is posted to `action`, and `typed`. */
async function fields(page: Page, action: string, typed: Record<string, string> = {}): Promise<Record<string, string>> {
  const hidden = await page
    .locator(`form[action="${action}"] input[type="hidden"]`)
    .evaluateAll((all) => all.map((one) => [(one as HTMLInputElement).name, (one as HTMLInputElement).value]));
  return { ...(Object.fromEntries(hidden) as Record<string, string>), ...typed };
}

/** What a list says of how many rows it has of `path`. */
const rows = (page: Page) => page.getByRole('main').getByRole('row').filter({ hasText: 'Done: Order salt' });

test('what a body refuses is said at its field, with what was typed, and nothing is written', async ({ page }) => {
  const path = await task(page);
  await page.getByRole('link', { name: 'Finish task' }).click();
  await expect(page).toHaveURL(`${path}/finish-task`);
  await page.getByLabel('How').fill('The depot had none.');
  await page.getByLabel('Minutes').fill('-1');
  await page.getByRole('button', { name: 'Finish task' }).click();
  // The body had written the note before it refused.
  await expect(page.locator('#field-minutes-error')).toContainText('It took some time.');
  await expect(page.getByLabel('How')).toHaveValue('The depot had none.');
  await page.goto('/notes');
  await expect(rows(page)).toHaveCount(0);
  await page.goto(path);
  await expect(page.locator('[data-field="status"]')).toHaveText('Todo');
});

test('a form sent twice is done once, and both lead to the same page', async ({ page }) => {
  const path = await task(page);
  await page.goto(`${path}/finish-task`);
  const form = await fields(page, `${path}/finish-task`, { how: 'Fine.', minutes: '5', parcel_id: '' });
  const send = () => page.request.post(`${path}/finish-task`, { form, maxRedirects: 0 });
  const answers = await Promise.all([send(), send()]);
  answers.push(await send());
  for (const answer of answers) {
    expect(answer.status()).toBe(302);
    expect(new URL(answer.headers().location ?? '', page.url()).pathname).toBe(path);
  }
  await page.goto('/notes');
  await expect(rows(page)).toHaveCount(1);
});

test('two drawings of one button, pressed at once, do it once, and the other is told why', async ({ page, context }) => {
  const path = await parcel(page);
  const other = await context.newPage();
  await other.goto(path);
  const forms = [await fields(page, `${path}/send-parcel`), await fields(other, `${path}/send-parcel`)];
  expect(forms[0]?.once).not.toBe(forms[1]?.once);
  await Promise.all(forms.map((form) => page.request.post(`${path}/send-parcel`, { form, maxRedirects: 0 })));
  // One was refused, and the page says so once, where the button was.
  await page.goto(path);
  await expect(page.getByRole('alert')).toHaveText('It has been sent already.');
  await expect(page.locator('[data-field="state"]')).toHaveText('Sent');
  await expect(page.getByRole('button', { name: 'Send parcel' })).toHaveCount(0);
});

test('a page opened before the row was done is refused with the reason', async ({ page, context }) => {
  const path = await parcel(page);
  const other = await context.newPage();
  await other.goto(path);
  await page.getByRole('button', { name: 'Send parcel' }).click();
  await expect(page.locator('[data-field="state"]')).toHaveText('Sent');
  await other.getByRole('button', { name: 'Send parcel' }).click();
  await expect(other.getByRole('alert')).toHaveText('It has been sent already.');
});

test("another user's row is not there, and a guest signs in first", async ({ page }) => {
  const path = await task(page);
  await page.goto(`${path}/finish-task`);
  const form = await fields(page, `${path}/finish-task`, { how: 'Mine now.', minutes: '5', parcel_id: '' });
  await page.context().clearCookies();
  await signIn(page, createUser('Hugo'));
  const token = await page.locator('input[name="_token"]').first().getAttribute('value');
  const posted = await page.request.post(`${path}/finish-task`, { form: { ...form, _token: token ?? '' }, maxRedirects: 0 });
  expect(posted.status()).toBe(404);
  expectAnswer(`${path}/finish-task`, 404);
  await page.goto(`${path}/finish-task`);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('404');
  await page.context().clearCookies();
  await page.goto(`${path}/finish-task`);
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('a form opens with what its address says, and offers the rows it is for alone', async ({ page }) => {
  const parcels = await parcel(page);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Order salt');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  const path = new URL(page.url()).pathname;
  await page.goto(`${path}/finish-task?minutes=40&how=%3Cb%3EQuick%3C%2Fb%3E`);
  await expect(page.getByLabel('Minutes')).toHaveValue('40');
  await expect(page.getByLabel('How')).toHaveValue('<b>Quick</b>');
  const choices = page.getByLabel('Parcel').getByRole('option');
  await expect(choices).toHaveCount(1);
  await page.goto(parcels);
  await page.getByRole('button', { name: 'Send parcel' }).click();
  await expect(page.locator('[data-field="state"]')).toHaveText('Sent');
  await page.goto(`${path}/finish-task`);
  await expect(choices).toHaveCount(2);
});

/** Signs `writer` in, who adds an announcement written by themselves, and gives its path. */
async function announced(page: Page, writer: string, title: string): Promise<string> {
  await signIn(page, createUser(writer, 'editor'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Written by').selectOption({ label: writer });
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  return new URL(page.url()).pathname;
}

test('an action held to whose rows is offered on theirs alone, and a post on another’s is refused', async ({ page }) => {
  const stamp = Date.now().toString(36);
  const [lin, ada, grace, zed] = ['Lin', 'Ada', 'Grace', 'Zed'].map((name) => `${name}-${stamp}`);
  const admin = createUser(grace, 'admin');
  createUser(zed);
  const theirs = await announced(page, lin, `The van ${stamp}`);
  await signOut(page);
  const own = await announced(page, ada, `The gate ${stamp}`);

  await page.goto(theirs);
  await expect(page.getByRole('link', { name: 'Pass on' })).toHaveCount(0);
  // Its form opens, and its post writes nothing and says why.
  await page.goto(`${theirs}/pass-announcement`);
  await page.getByLabel('To', { exact: true }).selectOption({ label: grace });
  await page.getByRole('button', { name: 'Pass on' }).click();
  await expect(page.getByText("It is another's to pass on.")).toBeVisible();
  await page.goto(theirs);
  await expect(page.locator('[data-field="written_by_id"]')).toHaveText(lin);

  await page.goto(own);
  await page.getByRole('link', { name: 'Pass on' }).click();
  await expect(page).toHaveURL(`${own}/pass-announcement`);
  await expect(page.getByLabel('To', { exact: true }).locator('option', { hasText: grace })).toHaveCount(1);
  // Its choices are the members of the staff: a user with no role is none.
  const choices = await page.getByLabel('To', { exact: true }).locator('option').allTextContents();
  expect(choices).toContain(grace);
  expect(choices).not.toContain(zed);
  await page.getByLabel('To', { exact: true }).selectOption({ label: grace });
  await page.getByRole('button', { name: 'Pass on' }).click();
  await expect(page).toHaveURL(own);
  await expect(page.getByRole('status')).toContainText('Passed on.');
  await expect(page.locator('[data-field="written_by_id"]')).toHaveText(grace);

  await signOut(page);
  await signIn(page, admin);
  await page.goto(theirs);
  await expect(page.getByRole('link', { name: 'Pass on' })).toHaveCount(1);
});
