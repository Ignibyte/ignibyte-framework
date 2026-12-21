/**
 * The `Loan` crud of the trial's `Library` module, under the guard: a
 * reference that searches the user's own books as one types, and moments typed and
 * shown in the browser's zone. The suite's browser is in Chicago and the
 * server keeps UTC, so a moment that is not converted is hours off.
 */

import { createUser, signIn, type User } from '../account';
import { expect, test, type Page } from '../guard';

let ada: User;
let ben: User;

test.beforeAll(() => {
  ada = createUser('Ada');
  ben = createUser('Ben');
});

/** Creates a book, and returns its page's path, `/books/<id>`. */
async function createBook(page: Page, title: string): Promise<string> {
  await page.goto('/books/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Author').fill('Someone');
  await page.getByRole('button', { name: 'Create book' }).click();
  await expect(page).toHaveURL(/\/books\/\d+$/);
  return new URL(page.url()).pathname;
}

/** Lends `book` through the form, due on the 15th of January at 09:30 in Chicago. */
async function lend(page: Page, book: string): Promise<string> {
  await page.goto('/loans/create');
  await page.getByLabel('Borrower').fill('Grace');
  await page.getByLabel('Book').fill(book);
  await page.getByLabel('Due at').fill('2027-01-15T09:30');
  await page.getByRole('button', { name: 'Create loan' }).click();
  await expect(page).toHaveURL(/\/loans\/\d+$/);
  return new URL(page.url()).pathname;
}

test("a reference offers the user's own rows as one types, and is shown by its name", async ({ browser, page }) => {
  const other = await browser.newContext();
  const theirs = await other.newPage();
  await signIn(theirs, ben);
  await createBook(theirs, "Ben's own");
  await other.close();

  await signIn(page, ada);
  await createBook(page, 'Persuasion');
  await createBook(page, 'Emma');
  await page.goto('/loans/create');
  // Each of the three titles has an `e`; Ben's is not Ada's to choose.
  await page.getByLabel('Book').pressSequentially('e');
  const offered = page.locator('#field-book_id-found option');
  await expect(offered).toHaveCount(2);
  const values = await offered.evaluateAll((options) => options.map((option) => option.getAttribute('value')));
  expect(values).toEqual([expect.stringMatching(/^Emma #\d+$/), expect.stringMatching(/^Persuasion #\d+$/)]);

  const loan = await lend(page, 'Persuasion');
  await expect(page.locator('[data-field="book_id"]')).toHaveText('Persuasion');
  await page.goto('/loans');
  await expect(page.getByRole('row').nth(1)).toContainText('Persuasion');
  await page.goto(`${loan}/edit`);
  await expect(page.getByLabel('Book')).toHaveValue(/^Persuasion #\d+$/);
});

test('a post that names a row the user may not choose is refused at the field', async ({ page }) => {
  await signIn(page, createUser('Olga'));
  await createBook(page, 'Emma');
  await page.goto('/loans/create');
  await page.getByLabel('Borrower').fill('Grace');
  await page.getByLabel('Due at').fill('2027-01-15T09:30');
  const book = page.getByLabel('Book');
  // An id that is no book of the user's, as a post need not come from what was offered.
  await book.fill('Emma #999999999');
  await page.getByRole('button', { name: 'Create loan' }).click();
  await expect(book).toHaveAccessibleDescription('No book is called that: pick one of those offered.');
  await expect(page).toHaveURL(/\/loans\/create$/);
});

test("a moment is typed and shown in the browser's zone, and kept in UTC", async ({ browser, page }) => {
  const user = createUser('Noor');
  await signIn(page, user);
  await createBook(page, 'Emma');
  const loan = await lend(page, 'Emma');
  const due = page.locator('[data-field="due_at"]');
  await expect(due).toHaveText('2027-01-15 09:30');
  await expect(due.locator('time')).toHaveAttribute('datetime', '2027-01-15T15:30:00Z');
  await expect(page.locator('[data-field="returned_at"]')).toHaveText('—');

  // The same row from Berlin, seven hours on.
  const far = await browser.newContext({ timezoneId: 'Europe/Berlin' });
  const there = await far.newPage();
  await signIn(there, user);
  await there.goto(loan);
  await expect(there.locator('[data-field="due_at"]')).toHaveText('2027-01-15 16:30');
  // An edit of another field leaves the moment as it was.
  await there.goto(`${loan}/edit`);
  await expect(there.getByLabel('Due at')).toHaveValue('2027-01-15T16:30');
  await there.getByLabel('Borrower').fill('Grace H.');
  await there.getByRole('button', { name: 'Save loan' }).click();
  await expect(there.locator('[data-field="borrower"]')).toHaveText('Grace H.');
  await far.close();

  await page.reload();
  await expect(due.locator('time')).toHaveAttribute('datetime', '2027-01-15T15:30:00Z');
});

test('a row that others refer to is kept, and its page says why', async ({ page }) => {
  await signIn(page, ada);
  const book = await createBook(page, 'Middlemarch');
  const loan = await lend(page, 'Middlemarch');
  await page.goto(book);
  const actions = page.locator('[data-slot="actions"]');
  await actions.getByRole('button', { name: 'Delete' }).click();
  await expect(actions.getByRole('alert')).toHaveText('Other rows refer to this book, so it was not deleted.');
  await expect(page).toHaveURL(new RegExp(`${book}$`));

  await page.goto(loan);
  await actions.getByRole('button', { name: 'Delete' }).click();
  await expect(page).toHaveURL(/\/loans$/);
  await page.goto(book);
  await actions.getByRole('button', { name: 'Delete' }).click();
  await expect(page).toHaveURL(/\/books$/);
});

test('a moment whose year has five digits is refused at its field', async ({ page }) => {
  await signIn(page, createUser('Iris'));
  await createBook(page, 'Emma');
  await page.goto('/loans/create');
  await page.getByLabel('Borrower').fill('Grace');
  await page.getByLabel('Book').fill('Emma');
  await page.getByLabel('Due at').fill('2027-01-15T09:30');
  await page.getByLabel('Due at').fill('12027-01-15T09:30');
  await page.getByRole('button', { name: 'Create loan' }).click();
  await expect(page.getByLabel('Due at')).toHaveAttribute('aria-invalid', 'true');
  await expect(page).toHaveURL(/\/loans\/create$/);
});
