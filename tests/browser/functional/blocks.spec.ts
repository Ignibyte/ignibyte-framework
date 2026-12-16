/**
 * A block, `YourTasks`: what a user has left to do, beside two pages, for
 * admins and editors. Who may not see it is sent nothing of it.
 */

import { createUser, signIn } from '../account';
import { expect, test, type Page } from '../guard';

/** The block on a page. */
const block = (page: Page) => page.locator('[data-slot="block-your-tasks"]');

/** Signs a new user of `role` in, with one task to do and one done. */
async function busy(page: Page, role?: string): Promise<void> {
  await signIn(page, createUser('Nora', role));
  for (const [title, status] of [['Order salt', 'todo'], ['Fix the gate', 'done']] as const) {
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Status').selectOption(status);
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
  }
}

test('a block is on the pages its spec names, for a role it is for', async ({ page }) => {
  await busy(page, 'editor');
  await page.goto('/reports');
  await expect(page.locator('[data-region="aside"]')).toBeVisible();
  await expect(block(page).getByRole('link')).toHaveText(['Order salt']);
  // A page that matches no pattern has neither the block nor its data.
  await page.goto('/open-tasks');
  await expect(block(page)).toHaveCount(0);
  const answer = await page.request.get('/open-tasks');
  expect(await answer.text()).not.toContain('your_tasks');
});

test('who may not see a block is sent nothing of it', async ({ page }) => {
  await busy(page);
  await page.goto('/reports');
  await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
  await expect(block(page)).toHaveCount(0);
  await expect(page.locator('[data-region="aside"]')).toBeHidden();
  const answer = await page.request.get('/reports');
  expect(await answer.text()).not.toContain('your_tasks');
  expect(await answer.text()).not.toContain('Order salt');
});

test('a block with nothing to show is not there', async ({ page }) => {
  await signIn(page, createUser('Nora', 'admin'));
  await page.goto('/reports');
  await expect(block(page)).toHaveCount(0);
});
