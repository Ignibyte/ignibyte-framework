/**
 * A dashboard: each panel reads its own query, a chart has every month of its
 * span with a zero for one with no row, and one panel is read again by itself,
 * or with scripts off the page is opened again. A panel over a range counts the
 * days the reader chose, this month until they choose.
 */

import { createUser, signIn } from '../account';
import { expect, test, type Page } from '../guard';

/** The first day of the month `back` months before this one, in UTC, as a date input takes it. */
function monthsAgo(back: number): string {
  const now = new Date();
  const day = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, 1));
  return day.toISOString().slice(0, 10);
}

/** The month `back` months before this one, as a chart names it: `June 2027`. */
function monthName(back: number): string {
  const day = new Date(`${monthsAgo(back)}T00:00:00Z`);
  return day.toLocaleString('en-US', { month: 'long', year: 'numeric', timeZone: 'UTC' });
}

/** Adds a task with `title`, a `budget` and a day it is due. */
async function addTask(page: Page, title: string, budget: string, due: string): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Budget').fill(budget);
  await page.getByLabel('Due').fill(due);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

/** A panel of the page, by its title. */
const panel = (page: Page, title: string) =>
  page.locator('section[data-panel]').filter({ has: page.getByRole('heading', { name: title, exact: true }) });

/** Signs in a new user who has three tasks: two due this month, one two months back. */
async function withTasks(page: Page): Promise<void> {
  await signIn(page, createUser('Ada'));
  await addTask(page, 'Order salt', '10.50', monthsAgo(0));
  await addTask(page, 'Count the till', '4.25', monthsAgo(0));
  await addTask(page, 'Mend the gate', '100', monthsAgo(2));
}

test('each panel says what was counted, and a month with no row is a zero', async ({ page }) => {
  await withTasks(page);
  await page.goto('/dashboard');
  await expect(page.getByRole('heading', { level: 1, name: 'Dashboard' })).toBeVisible();
  const open = panel(page, 'Open');
  await expect(open).toContainText('3');
  await expect(open).toContainText('3 more than in');
  const budget = panel(page, 'Budget');
  await expect(budget.getByRole('paragraph').first()).toHaveText(
    `14.75 in ${monthName(0)}, 14.75 more than in ${monthName(1).split(' ')[0]}. The most was 100.00, in ${monthName(2)}.`,
  );
  await budget.getByText('Show as a table').click();
  const rows = budget.getByRole('table').getByRole('row');
  await expect(rows).toHaveCount(13);
  await expect(rows.filter({ hasText: monthName(1) })).toContainText('0.00');
  await expect(rows.filter({ hasText: monthName(2) })).toContainText('100.00');
  const status = panel(page, 'By status');
  await expect(status.getByRole('row', { name: /Todo/ })).toContainText('3');
  await expect(status).toContainText('Todo has the most, 3 of 3.');
  await expect(panel(page, 'Weight')).toContainText('There is none yet.');
});

test('a panel read again is read by itself, and the rest of the page stays', async ({ page }) => {
  await withTasks(page);
  await page.goto('/dashboard');
  const status = panel(page, 'By status');
  await expect(status.getByRole('row', { name: /Todo/ })).toContainText('3');
  await addTaskElsewhere(page);
  const answer = page.waitForResponse((response) => response.url().endsWith('/dashboard'));
  await status.getByRole('link', { name: 'Refresh: By status' }).click();
  const body = await (await answer).text();
  expect(body).toContain('data-target="main/by_status"');
  expect(body).not.toContain('data-panel="budget"');
  await expect(status.getByRole('row', { name: /Todo/ })).toContainText('4');
  // The other panels were not read again.
  await expect(panel(page, 'Open').locator('p').first()).toHaveText('3');
});

/** The last day of the month `back` months before this one, as a date input takes it. */
function monthEnd(back: number): string {
  const first = new Date(`${monthsAgo(back - 1)}T00:00:00Z`);
  return new Date(first.getTime() - 86_400_000).toISOString().slice(0, 10);
}

/** Chooses the days from `from` to `to` in the page's range form. */
async function choose(page: Page, from: string, to: string): Promise<void> {
  await page.getByLabel('From', { exact: true }).fill(from);
  await page.getByLabel('To', { exact: true }).fill(to);
  await page.getByRole('button', { name: 'Show' }).click();
  await expect(page).toHaveURL(`/dashboard?from=${from}&to=${to}`);
}

test('a panel over a range counts the days chosen, this month at first', async ({ page }) => {
  await withTasks(page);
  await page.goto('/dashboard');
  await expect(page.getByLabel('From', { exact: true })).toHaveValue(monthsAgo(0));
  await expect(page.getByLabel('To', { exact: true })).toHaveValue(monthEnd(0));
  await expect(panel(page, 'Added').locator('p').first()).toHaveText('3');
  await choose(page, monthsAgo(2), monthEnd(1));
  await expect(panel(page, 'Added').locator('p').first()).toHaveText('0');
  await expect(page.getByLabel('From', { exact: true })).toHaveValue(monthsAgo(2));
});

/** Adds a task in another tab, so the dashboard open in `page` is behind. */
async function addTaskElsewhere(page: Page): Promise<void> {
  const other = await page.context().newPage();
  await addTask(other, 'Ring the bank', '2', monthsAgo(0));
  await other.close();
}

test.describe('with scripts off', () => {
  test.use({ javaScriptEnabled: false });

  test('a panel read again opens the page again', async ({ page }) => {
    await withTasks(page);
    await page.goto('/dashboard');
    await panel(page, 'By status').getByRole('link', { name: 'Refresh: By status' }).click();
    await expect(page).toHaveURL(/\/dashboard$/);
    await expect(page.getByRole('heading', { level: 1, name: 'Dashboard' })).toBeVisible();
    await expect(panel(page, 'Budget')).toBeVisible();
  });

  test('a range is chosen by opening the page again', async ({ page }) => {
    await withTasks(page);
    await page.goto('/dashboard');
    await choose(page, monthsAgo(2), monthEnd(1));
    await expect(panel(page, 'Added').locator('p').first()).toHaveText('0');
    await choose(page, monthsAgo(1), monthEnd(0));
    await expect(panel(page, 'Added').locator('p').first()).toHaveText('3');
  });
});

test('the page as it is drawn', async ({ page }) => {
  await withTasks(page);
  await page.goto('/dashboard');
  await page.screenshot({ path: 'test-results/dashboard.png', fullPage: true });
});
