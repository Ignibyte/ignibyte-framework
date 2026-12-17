/**
 * A list that is searched, narrowed, sorted and summed: the `[list]` of the
 * trial's `Task` and of its `Loan`, whose filters have a value of each kind.
 */

import { createUser, signIn } from '../account';
import { expect, test, type Page } from '../guard';

/** One task, as the crud's form takes it. */
interface Task {
  title: string;
  priority: string;
  budget?: string;
  due?: string;
  status?: string;
}

/** Three tasks that differ in each thing a list is narrowed or sorted by. */
const TASKS: Task[] = [
  { title: 'Paint the fence', priority: '3', budget: '40.50', due: '2027-03-01', status: 'todo' },
  { title: 'Paint the gate', priority: '1', budget: '9.75', due: '2027-04-01', status: 'doing' },
  { title: 'Mow', priority: '2' },
];

async function create(page: Page, task: Task): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(task.title);
  await page.getByLabel('Priority').fill(task.priority);
  if (task.budget !== undefined) await page.getByLabel('Budget').fill(task.budget);
  if (task.due !== undefined) await page.getByLabel('Due').fill(task.due);
  if (task.status !== undefined) await page.getByLabel('Status').selectOption(task.status);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

/** The first column of the list, in order. */
function titles(page: Page) {
  return page.locator('tbody tr td:first-child');
}

/** Signs in a new user who has [`TASKS`], and opens their list. */
async function begin(page: Page): Promise<void> {
  await signIn(page, createUser('Ada'));
  for (const task of TASKS) await create(page, task);
  await page.goto('/tasks');
  await expect(titles(page)).toHaveCount(3);
}

test('typing asks once for the list alone, keeps the focus, and Back leaves the search', async ({ page }) => {
  await begin(page);
  const asked: (string | undefined)[] = [];
  page.on('request', (request) => {
    if (request.headers()['tessera-request'] !== undefined) asked.push(request.headers()['tessera-targets']);
  });
  const search = page.getByLabel('Search', { exact: true });
  await search.pressSequentially('paint', { delay: 20 });
  await expect(titles(page)).toHaveText(['Paint the gate', 'Paint the fence']);
  expect(asked).toEqual(['main']);
  await expect(search).toBeFocused();
  await search.pressSequentially(' the g', { delay: 20 });
  await expect(titles(page)).toHaveText(['Paint the gate']);
  await expect(page).toHaveURL(/search=paint\+the\+g$/);
  await expect(page.getByRole('status')).toHaveText('1 row');
  // Enter asks for the same list, and adds no step.
  await Promise.all([page.waitForResponse(/search=paint/), search.press('Enter')]);

  await page.goBack();
  await expect(page).toHaveURL(/\/tasks$/);
  await expect(titles(page)).toHaveCount(3);
  await expect(search).toHaveValue('');
});

test('Enter before the pause is over adds no step of its own', async ({ page }) => {
  await begin(page);
  const search = page.getByLabel('Search', { exact: true });
  await search.pressSequentially('paint', { delay: 20 });
  await expect(page).toHaveURL(/search=paint$/);
  await search.pressSequentially(' the g', { delay: 20 });
  await search.press('Enter');
  await expect(page).toHaveURL(/search=paint\+the\+g$/);
  await expect(titles(page)).toHaveText(['Paint the gate']);

  await page.goBack();
  await expect(page).toHaveURL(/\/tasks$/);
  await expect(titles(page)).toHaveCount(3);
});

test('a search replaces the region alone, and Back leaves it, then the list', async ({ page }) => {
  await begin(page);
  await page.goto('/');
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Tasks', exact: true }).click();
  await expect(titles(page)).toHaveCount(3);
  const header = page.locator('[data-region="header"]');
  await header.evaluate((one) => void (one.dataset.mark = 'kept'));
  const search = page.getByLabel('Search', { exact: true });
  for (const [typed, found] of [['paint', 2], [' the g', 1]] as const) {
    await search.pressSequentially(typed, { delay: 20 });
    await expect(titles(page)).toHaveCount(found);
  }
  await expect(header).toHaveAttribute('data-mark', 'kept');

  await page.goBack();
  await expect(page).toHaveURL('/tasks');
  await expect(titles(page)).toHaveCount(3);
  await expect(search).toHaveValue('');
  await page.goBack();
  await expect(page).toHaveURL('/');
});

test('a late answer is not drawn over what is being typed', async ({ page }) => {
  await begin(page);
  await page.route(/search=/, async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 600));
    await route.continue();
  });
  const search = page.getByLabel('Search', { exact: true });
  await search.pressSequentially('paint', { delay: 20 });
  await page.waitForRequest(/search=paint$/);
  await search.pressSequentially(' the gate', { delay: 80 });
  await expect(titles(page)).toHaveText(['Paint the gate']);
  await expect(search).toHaveValue('paint the gate');
  await expect(page).toHaveURL(/search=paint\+the\+gate$/);
});

test('a range, a choice and a search narrow the list together, and the totals are of what is left', async ({
  page,
}) => {
  await begin(page);
  const totals = page.locator('[data-slot="list-totals"]');
  await expect(totals).toContainText(/Count\s*3/);
  await expect(totals).toContainText(/Budget\s*50\.25/);

  await page.getByLabel('Priority from').fill('2');
  await expect(titles(page)).toHaveText(['Mow', 'Paint the fence']);
  await expect(totals).toContainText(/Budget\s*40\.50/);
  await page.getByLabel('Status').selectOption('todo');
  await page.getByLabel('Due to').fill('2027-03-01');
  await expect(titles(page)).toHaveText(['Paint the fence']);
  await expect(page).toHaveURL('/tasks?status=todo&priority_from=2&due_to=2027-03-01');

  // The address holds all of it.
  await page.reload();
  await expect(titles(page)).toHaveText(['Paint the fence']);
  await expect(page.getByLabel('Priority from')).toHaveValue('2');
  await expect(page.getByLabel('Status')).toHaveValue('todo');
});

test('a header sorts by its column, then in reverse, and keeps the search', async ({ page }) => {
  await begin(page);
  await page.goto('/tasks?search=paint');
  const header = page.getByRole('columnheader', { name: 'Priority' });
  await expect(header).toHaveAttribute('aria-sort', 'none');
  await header.getByRole('link').click();
  await expect(titles(page)).toHaveText(['Paint the gate', 'Paint the fence']);
  await expect(header).toHaveAttribute('aria-sort', 'ascending');
  await header.getByRole('link').click();
  await expect(titles(page)).toHaveText(['Paint the fence', 'Paint the gate']);
  await expect(header).toHaveAttribute('aria-sort', 'descending');
  await expect(page).toHaveURL('/tasks?sort=priority&order=desc&search=paint');
});

test('what cannot be read is as if it were not asked, and a page past the last is the last', async ({ page }) => {
  await begin(page);
  await page.goto('/tasks?priority_from=x&status=nothing&due_to=never&sort=owner_id&order=up&page=99');
  await expect(titles(page)).toHaveText(['Mow', 'Paint the gate', 'Paint the fence']);
  await expect(page.getByLabel('Priority from')).toHaveValue('');
});

test("a filter offers the values and the rows of the user's own alone", async ({ browser, page }) => {
  async function lend(of: Page, title: string, borrower: string): Promise<void> {
    await of.goto('/books/create');
    await of.getByLabel('Title').fill(title);
    await of.getByLabel('Author').fill('Somebody');
    await of.getByRole('button', { name: 'Create book' }).click();
    await expect(of).toHaveURL(/\/books\/\d+$/);
    await of.goto('/loans/create');
    await of.getByLabel('Borrower').fill(borrower);
    await of.getByLabel('Book').selectOption(title);
    await of.getByLabel('Due at').fill('2027-01-01T09:00');
    await of.getByRole('button', { name: 'Create loan' }).click();
    await expect(of).toHaveURL(/\/loans\/\d+$/);
  }
  const other = await browser.newContext();
  const theirs = await other.newPage();
  await signIn(theirs, createUser('Ben'));
  await lend(theirs, "Ben's book", 'Cleo');
  await other.close();

  await signIn(page, createUser('Ada'));
  await lend(page, 'Dune', 'Dot');
  await lend(page, 'Emma', 'Eve');
  await page.goto('/loans');
  await expect(page.getByLabel('Borrower').locator('option')).toHaveText(['Borrower: any', 'Dot', 'Eve']);
  await expect(page.getByLabel('Book').locator('option')).toHaveText(['Book: any', 'Dune', 'Emma']);
  await page.getByLabel('Book').selectOption('Emma');
  await expect(titles(page)).toHaveText(['Eve']);
  await expect(page.getByLabel('Book')).toHaveValue(/\d+/);
  await page.getByLabel('Borrower').selectOption('Dot');
  await expect(page.locator('[data-region="main"]')).toContainText('Nothing matches.');
});
