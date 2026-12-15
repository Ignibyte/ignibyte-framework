/**
 * The `Book` crud of the trial's `Library` module, under the guard. Its
 * handlers know the user only as the id the module's provider resolves, so
 * this holds the three answers that rest on it: the owner's, another
 * user's and a guest's.
 */

import { createUser, signIn, type User } from '../account';
import { checkRegions, expect, gotoExpecting, test } from '../guard';

let ada: User;
let ben: User;

test.beforeAll(() => {
  ada = createUser('Ada');
  ben = createUser('Ben');
});

test("a guest who asks for a module's list is sent to sign in", async ({ page }) => {
  await page.goto('/books');
  await expect(page).toHaveURL(/\/sign-in$/);
});

test("a module's crud is reached from the nav, and its owner creates, edits and deletes", async ({ page }) => {
  await signIn(page, ada);
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Books' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Books' })).toBeVisible();
  await page.locator('[data-region="actions"]').getByRole('link', { name: 'New book' }).click();
  await page.getByLabel('Title').fill('Emma');
  await page.getByLabel('Author').fill('Jane Austen');
  await page.getByLabel('Status').selectOption('reading');
  await page.getByRole('button', { name: 'Create book' }).click();
  await expect(page).toHaveURL(/\/books\/\d+$/);
  await expect(page.locator('[data-field="author"]')).toHaveText('Jane Austen');
  await checkRegions(page);

  await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
  await page.getByLabel('Status').selectOption('read');
  await page.getByRole('button', { name: 'Save book' }).click();
  await expect(page.locator('[data-field="status"]')).toHaveText('Read');

  await page.locator('[data-region="actions"]').getByRole('button', { name: 'Delete' }).click();
  await expect(page).toHaveURL(/\/books$/);
  await expect(page.getByRole('link', { name: 'Emma' })).toHaveCount(0);
});

test("another user's book is not there", async ({ browser, page }) => {
  await signIn(page, ada);
  await page.goto('/books/create');
  await page.getByLabel('Title').fill("Ada's own");
  await page.getByLabel('Author').fill('Ada');
  await page.getByRole('button', { name: 'Create book' }).click();
  await expect(page).toHaveURL(/\/books\/\d+$/);
  const book = new URL(page.url()).pathname;

  const other = await browser.newContext();
  const theirs = await other.newPage();
  await signIn(theirs, ben);
  await gotoExpecting(theirs, book, 404);
  await gotoExpecting(theirs, `${book}/edit`, 404);
  await theirs.goto('/books');
  await expect(theirs.locator('[data-region="main"]')).not.toContainText("Ada's own");
  await other.close();
});

test('a title the user has already is refused at its field, on a new book and on an edit', async ({ page }) => {
  const user = createUser('Una');
  await signIn(page, user);
  for (const title of ['Emma', 'Persuasion']) {
    await page.goto('/books/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Author').fill('Jane Austen');
    await page.getByRole('button', { name: 'Create book' }).click();
    await expect(page).toHaveURL(/\/books\/\d+$/);
  }
  await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
  await page.getByLabel('Title').fill('Emma');
  await page.getByRole('button', { name: 'Save book' }).click();
  await expect(page.getByLabel('Title')).toHaveAccessibleDescription('The title has already been taken.');

  await page.goto('/books/create');
  await page.getByLabel('Title').fill('Emma');
  await page.getByLabel('Author').fill('Jane Austen');
  await page.getByRole('button', { name: 'Create book' }).click();
  await expect(page.getByLabel('Title')).toHaveAccessibleDescription('The title has already been taken.');
});
