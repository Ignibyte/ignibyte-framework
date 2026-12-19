/**
 * A page `make:list` wrote, over the trial's `Task`: the user's own rows in
 * the spec's order, narrowed by its filters, five to a page.
 */

import { createUser, signIn } from '../account';
import { checkRegions, expect, test, type Page } from '../guard';

/** Creates a task through the crud's form. */
async function task(page: Page, title: string, due: string, status: string): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  if (due !== '') await page.getByLabel('Due').fill(due);
  await page.getByLabel('Status').selectOption(status);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

/** The first column of the list, in order. */
function titles(page: Page) {
  return page.locator('tbody tr td:first-child');
}

test("the list holds the user's rows in the spec's order, and each links to its page", async ({ browser, page }) => {
  const other = await browser.newContext();
  const theirs = await other.newPage();
  await signIn(theirs, createUser('Ben'));
  await task(theirs, "Ben's own", '2027-01-01', 'todo');
  await other.close();

  await signIn(page, createUser('Ada'));
  await task(page, 'Second', '2027-02-02', 'todo');
  await task(page, 'Last, with no date', '', 'todo');
  await task(page, 'First', '2027-02-01', 'doing');
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Open tasks' }).click();
  await expect(page).toHaveURL(/\/open-tasks$/);
  await expect(page.getByRole('columnheader')).toHaveText(['Title', 'Due', 'Status']);
  await expect(titles(page)).toHaveText(['First', 'Second', 'Last, with no date']);
  await checkRegions(page);
  await page.getByRole('link', { name: 'First' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
});

test('a filter and a search narrow the list, and the pager keeps both', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  for (const nth of [1, 2, 3, 4, 5, 6]) await task(page, `Job ${nth}`, `2027-03-0${nth}`, 'todo');
  await task(page, 'Job done', '2027-03-01', 'done');
  await page.goto('/open-tasks');
  await page.getByLabel('Status').selectOption('todo');
  await page.getByLabel('Search', { exact: true }).fill('Job');
  await page.getByRole('button', { name: 'Search' }).click();
  await expect(page).toHaveURL(/status=todo/);
  await expect(titles(page)).toHaveText(['Job 1', 'Job 2', 'Job 3', 'Job 4', 'Job 5']);
  await expect(page.getByLabel('Status')).toHaveValue('todo');
  await page.getByRole('link', { name: 'Next' }).click();
  await expect(titles(page)).toHaveText(['Job 6']);
  await expect(page).toHaveURL(/status=todo/);

  await page.getByLabel('Status').selectOption('doing');
  await page.getByLabel('Search', { exact: true }).fill('');
  await page.getByRole('button', { name: 'Search' }).click();
  await expect(page.locator('[data-region="main"]')).toContainText('Nothing matches.');

  // A value that is none of the filter's is as if it were not given.
  await page.goto('/open-tasks?status=bogus');
  await expect(titles(page)).toHaveCount(5);
  await expect(page.getByLabel('Status')).toHaveValue('');
});

test('the address holds the order only when the reader chose one', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await task(page, 'Sweep the yard', '2027-03-02', 'todo');
  await task(page, 'Paint the yard', '2027-03-01', 'todo');
  await page.goto('/open-tasks');
  await page.getByLabel('Search', { exact: true }).fill('yard');
  await expect(page).toHaveURL(/\?search=yard$/);
  await expect(titles(page)).toHaveText(['Paint the yard', 'Sweep the yard']);

  await page.getByRole('link', { name: 'Title' }).click();
  await expect(page).toHaveURL(/sort=title&order=asc/);
  await page.getByLabel('Search', { exact: true }).fill('the');
  await expect(page).toHaveURL(/sort=title&order=asc&search=the$/);
  await expect(titles(page)).toHaveText(['Paint the yard', 'Sweep the yard']);
});
