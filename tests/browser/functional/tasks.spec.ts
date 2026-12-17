/**
 * The `Task` crud, whose entity has a field of each type a crud's form
 * takes: what a form posts is what the row holds, an empty optional field
 * is empty in the row, and a value its column cannot hold is refused at
 * its field.
 */

import { createUser, signIn, type User } from '../account';
import { expect, test, type Page } from '../guard';

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

/** The value the row's page shows for `field`. */
function shown(page: Page, field: string) {
  return page.locator(`[data-field="${field}"]`);
}

test('the create form opens with the defaults of the spec', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  await expect(page.getByLabel('Priority')).toHaveValue('0');
  await expect(page.getByLabel('Status')).toHaveValue('todo');
  await expect(page.getByLabel('Done')).not.toBeChecked();
  await expect(page.getByLabel('Title')).toHaveValue('');
});

test('a form posts a value of each type, and the row holds what was typed', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Everything');
  await page.getByLabel('Details').fill('Two\nlines');
  await page.getByLabel('Priority').fill('-3');
  await page.getByLabel('Estimate').fill('9007199254740991');
  await page.getByLabel('Budget').fill('999999.99');
  await page.getByLabel('Done').check();
  await page.getByLabel('Due').fill('2027-02-28');
  await page.getByLabel('Status').selectOption('doing');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  await expect(shown(page, 'title')).toHaveText('Everything');
  await expect(shown(page, 'details')).toHaveText('Two\nlines');
  await expect(shown(page, 'priority')).toHaveText('-3');
  await expect(shown(page, 'estimate')).toHaveText('9007199254740991');
  await expect(shown(page, 'budget')).toHaveText('999999.99');
  await expect(shown(page, 'done')).toHaveText('Yes');
  await expect(shown(page, 'due')).toHaveText('2027-02-28');
  await expect(shown(page, 'status')).toHaveText('Doing');

  // The edit form opens with the row, and an emptied optional field is emptied in the row.
  await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
  await expect(page.getByLabel('Estimate')).toHaveValue('9007199254740991');
  await expect(page.getByLabel('Budget')).toHaveValue('999999.99');
  await expect(page.getByLabel('Done')).toBeChecked();
  await expect(page.getByLabel('Due')).toHaveValue('2027-02-28');
  await expect(page.getByLabel('Status')).toHaveValue('doing');
  await page.getByLabel('Budget').fill('');
  await page.getByLabel('Done').uncheck();
  await page.getByRole('button', { name: 'Save task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  await expect(shown(page, 'budget')).toHaveText('—');
  await expect(shown(page, 'done')).toHaveText('No');
  await expect(shown(page, 'estimate')).toHaveText('9007199254740991');
});

test('a task with only its required fields leaves the optional ones empty', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Only required');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  await expect(shown(page, 'details')).toHaveText('—');
  await expect(shown(page, 'priority')).toHaveText('0');
  await expect(shown(page, 'estimate')).toHaveText('—');
  await expect(shown(page, 'budget')).toHaveText('—');
  await expect(shown(page, 'done')).toHaveText('No');
  await expect(shown(page, 'due')).toHaveText('—');
  await expect(shown(page, 'status')).toHaveText('Todo');
});

test('a value its column cannot hold is refused at its field', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('x'.repeat(121));
  await page.getByLabel('Priority').fill('2147483648');
  await page.getByLabel('Estimate').fill('9007199254740993');
  await page.getByLabel('Budget').fill('1000000.00');
  await page.getByRole('button', { name: 'Create task' }).click();
  const summary = page.locator('[data-error-summary]');
  await expect(summary).toContainText('There are 4 problems');
  // What was typed is kept whole, so nothing is lost without a word of it.
  await expect(page.getByLabel('Title')).toHaveValue('x'.repeat(121));
  for (const label of ['Title', 'Priority', 'Estimate', 'Budget']) {
    await expect(page.getByLabel(label), `the ${label} field`).toHaveAttribute('aria-invalid', 'true');
  }
  await expect(page.getByLabel('Budget')).toHaveAccessibleDescription(/between -999999.99 and 999999.99/);
  await expect(page).toHaveURL(/\/tasks\/create$/);
  await page.getByLabel('Title').fill('Short');
  await page.getByLabel('Budget').fill('12.345');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page.getByLabel('Budget')).toHaveAccessibleDescription(/0-2 decimal places/);
});
