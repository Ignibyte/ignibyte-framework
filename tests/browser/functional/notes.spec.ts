/**
 * The `Note` crud `ignibyte make:crud` wrote, under the guard: its pages
 * from the list to a deletion, the errors of an empty form, another user's
 * note answered as not there, and an edit of a note that changed after its
 * form was opened.
 */

import { createUser, signIn, type User } from '../account';
import { checkRegions, expect, expectAnswer, gotoExpecting, test, type Page } from '../guard';

let ada: User;
let ben: User;

test.beforeAll(() => {
  ada = createUser('Ada');
  ben = createUser('Ben');
});

/** Creates a note through the form, and returns its page's path, `/notes/<id>`. */
async function createNote(page: Page, title: string, body: string): Promise<string> {
  await page.goto('/notes/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Body').fill(body);
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  return new URL(page.url()).pathname;
}

test('a guest who asks for the notes is sent to sign in', async ({ page }) => {
  await page.goto('/notes');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test('an empty form says what is wrong at each field and in a summary', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/notes/create');
  await expect(page.getByRole('heading', { level: 1, name: 'New note' })).toBeVisible();
  await page.getByRole('button', { name: 'Create note' }).click();
  const title = page.getByLabel('Title');
  await expect(title).toHaveAttribute('aria-invalid', 'true');
  expect(await title.getAttribute('aria-describedby'), "the title field's aria-describedby").toBe('field-title-error');
  await expect(title).toHaveAccessibleDescription('The title field is required.');
  await expect(page.getByLabel('Body')).toHaveAccessibleDescription('The body field is required.');
  const summary = page.locator('[data-error-summary]');
  await expect(summary).toHaveAttribute('role', 'alert');
  await expect(summary).toContainText('There are 2 problems');
  // One line a field, in the form's order, each a link to its control.
  await expect(summary.getByRole('link')).toHaveText(['The title field is required.', 'The body field is required.']);
  await expect(summary.getByRole('link').first()).toHaveAttribute('href', '#field-title');
  await expect(summary).toBeFocused();
  await expect(page).toHaveURL(/\/notes\/create$/);
});

test('a note is created, listed, searched for, edited and deleted through its pages', async ({ page }) => {
  await signIn(page, ada);
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Notes' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Notes' })).toBeVisible();
  await page.locator('[data-slot="actions"]').getByRole('link', { name: 'New note' }).click();
  await expect(page).toHaveURL(/\/notes\/create$/);
  await page.getByLabel('Title').fill('Groceries');
  await page.getByLabel('Body').fill('Eggs\nBread');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  await expect(page.locator('[data-field="title"]')).toHaveText('Groceries');
  await expect(page.locator('[data-field="body"]')).toHaveText('Eggs\nBread');
  await checkRegions(page);

  await createNote(page, 'Packing', 'Socks');
  await page.goto('/notes');
  const list = page.locator('[data-slot="list-view"]');
  // Newest first.
  await expect(list.getByRole('row').nth(1)).toContainText('Packing');
  await expect(list.getByRole('link', { name: 'Groceries' })).toBeVisible();
  await list.getByRole('searchbox', { name: 'Search' }).fill('bread');
  await list.getByRole('button', { name: 'Search' }).click();
  await expect(page).toHaveURL(/\/notes\?search=bread$/);
  await expect(list.getByRole('link', { name: 'Groceries' })).toBeVisible();
  await expect(list.getByRole('link', { name: 'Packing' })).toHaveCount(0);

  await list.getByRole('link', { name: 'Groceries' }).click();
  await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Edit note' })).toBeVisible();
  await expect(page.getByLabel('Title')).toHaveValue('Groceries');
  await page.getByLabel('Title').fill('Shopping');
  await page.getByRole('button', { name: 'Save note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
  await expect(page.locator('[data-field="title"]')).toHaveText('Shopping');

  await page.locator('[data-slot="actions"]').getByRole('button', { name: 'Delete' }).click();
  await expect(page).toHaveURL(/\/notes$/);
  await expect(list.getByRole('link', { name: 'Shopping' })).toHaveCount(0);
  await expect(list.getByRole('link', { name: 'Packing' })).toBeVisible();
});

test("another user's note is not there: 404 to read, edit, save or delete, and not in their list", async ({
  browser,
  page,
}) => {
  await signIn(page, ada);
  const note = await createNote(page, "Ada's own", 'Private');

  const other = await browser.newContext();
  const theirs = await other.newPage();
  await signIn(theirs, ben);
  await gotoExpecting(theirs, note, 404);
  await gotoExpecting(theirs, `${note}/edit`, 404);
  // A write needs the session's token, so a 404 is the handler's answer
  // and not the CSRF middleware's.
  const cookies = await other.cookies();
  const token = decodeURIComponent(cookies.find((cookie) => cookie.name === 'XSRF-TOKEN')?.value ?? '');
  expect(token, "Ben's XSRF token").not.toBe('');
  const headers = { 'X-XSRF-TOKEN': token };
  const saved = await theirs.request.put(`${note}/edit`, { headers, form: { title: 'Taken', body: 'Mine now', version: '1' } });
  expect(saved.status(), "saving another user's note").toBe(404);
  const deleted = await theirs.request.delete(note, { headers });
  expect(deleted.status(), "deleting another user's note").toBe(404);
  await theirs.goto('/notes');
  await expect(theirs.getByRole('heading', { level: 1, name: 'Notes' })).toBeVisible();
  await expect(theirs.locator('[data-region="main"]')).not.toContainText("Ada's own");
  await other.close();

  await page.goto(note);
  await expect(page.locator('[data-field="title"]')).toHaveText("Ada's own");
  await expect(page.locator('[data-field="body"]')).toHaveText('Private');
});

test('an edit of a note that changed after its form was opened saves nothing and answers 409', async ({
  context,
  page,
}) => {
  await signIn(page, ada);
  const note = await createNote(page, 'Draft', 'First words');
  const second = await context.newPage();
  await page.goto(`${note}/edit`);
  await second.goto(`${note}/edit`);

  await page.getByLabel('Title').fill('Saved first');
  await page.getByRole('button', { name: 'Save note' }).click();
  await expect(page).toHaveURL(new RegExp(`${note}$`));

  await second.getByLabel('Title').fill('Saved second');
  expectAnswer(`${note}/edit`, 409);
  const [answer] = await Promise.all([
    second.waitForResponse((response) => response.request().method() === 'POST'),
    second.getByRole('button', { name: 'Save note' }).click(),
  ]);
  expect(answer.status(), 'the status of the stale save').toBe(409);
  await expect(second.locator('[data-slot="stale"]')).toContainText('This was changed after you opened the form');
  // The form shows the note as the first save left it.
  await expect(second.getByLabel('Title')).toHaveValue('Saved first');
  await page.reload();
  await expect(page.locator('[data-field="title"]')).toHaveText('Saved first');

  // The answer is at the form's own address, so an error after it comes back to the form.
  await expect(second).toHaveURL(new RegExp(`${note}/edit$`));
  await second.getByLabel('Title').fill('');
  await second.getByRole('button', { name: 'Save note' }).click();
  await expect(second.getByLabel('Title')).toHaveAccessibleDescription('The title field is required.');
  await expect(second).toHaveURL(new RegExp(`${note}/edit$`));

  // The form now carries the note's version, so the change can be made again.
  await second.getByLabel('Title').fill('Saved second');
  await second.getByRole('button', { name: 'Save note' }).click();
  await expect(second).toHaveURL(new RegExp(`${note}$`));
  await expect(second.locator('[data-field="title"]')).toHaveText('Saved second');
});

test('what was typed in a refused edit can be read again as it was, and only by its user', async ({ page, context }) => {
  await signIn(page, ada);
  const note = await createNote(page, 'Plan', 'As it was');
  const second = await context.newPage();
  await second.goto(`${note}/edit`);
  await page.goto(`${note}/edit`);
  await page.getByLabel('Body').fill('Saved by the first');
  await page.getByRole('button', { name: 'Save note' }).click();
  await expect(page).toHaveURL(new RegExp(`${note}$`));

  const draft = 'First line\n  <b id="planted">second</b> & "third"\n\nlast';
  await second.getByLabel('Body').fill(draft);
  expectAnswer(`${note}/edit`, 409);
  await second.getByRole('button', { name: 'Save note' }).click();
  await expect(second.locator('[data-slot="stale"]')).toContainText('What you had typed is under it.');
  const typed = second.locator('[data-slot="typed"]');
  await expect(typed.locator('dd')).toBeHidden();
  await typed.getByText('What you had typed').click();
  await expect(typed.locator('dd')).toBeVisible();
  // The title was not touched, so the body alone is told; its text is text.
  await expect(typed.locator('dt')).toHaveText(['Body']);
  expect((await typed.locator('dd').textContent())?.replace(/\r\n/g, '\n')).toBe(draft);
  await expect(typed.locator('dd')).toHaveCSS('white-space', 'pre-wrap');
  await expect(second.locator('#planted')).toHaveCount(0);
  await expect(second.getByLabel('Body')).toHaveValue('Saved by the first');
  await expect(typed.locator('input, textarea, select')).toHaveCount(0);

  // It was the answer to that post alone: nobody finds it kept.
  await second.goto(`${note}/edit`);
  await expect(second.locator('[data-slot="typed"]')).toHaveCount(0);
  await expect(second.getByLabel('Body')).toHaveValue('Saved by the first');
});

test('an id no row can have is not there, and a NUL in a search is no error', async ({ page }) => {
  await signIn(page, ada);
  await createNote(page, 'Baking', 'Flour');
  await gotoExpecting(page, '/notes/18446744073709551615', 404);
  await page.goto('/notes?search=%00baking');
  await expect(page.getByRole('link', { name: 'Baking' }).first()).toBeVisible();
});

test('a page past the last is the last', async ({ page }) => {
  await signIn(page, ada);
  await createNote(page, 'Only one', 'Here');
  await page.goto('/notes?page=99');
  await expect(page.getByRole('link', { name: 'Only one' })).toBeVisible();
});

test('the list is sent its columns, and not a long text', async ({ page }) => {
  await signIn(page, ada);
  const body = `Long ${ada.email} text`;
  await createNote(page, 'Columns', body);
  const list = await (await page.request.get('/notes')).text();
  expect(list).toContain('Columns');
  expect(list, "the list's page").not.toContain(body);
});

test('a form says which field may be left out, and each refusal takes the focus', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  await expect(page.getByLabel('Title')).toHaveAttribute('aria-required', 'true');
  await expect(page.getByLabel('Details')).not.toHaveAttribute('aria-required');
  await expect(page.locator('label[for="field-details"]')).toContainText('(optional)');
  await expect(page.locator('label[for="field-title"]')).not.toContainText('(optional)');

  const summary = page.locator('[data-error-summary]');
  const create = page.getByRole('button', { name: 'Create task' });
  await create.click();
  await expect(summary).toContainText('The title field is required.');
  await expect(summary).toBeFocused();
  // One error again, at another field.
  await page.getByLabel('Title').fill('Named');
  await page.getByLabel('Priority').fill('many');
  await create.click();
  await expect(summary).not.toContainText('The title field is required.');
  await expect(summary).toBeFocused();
});
