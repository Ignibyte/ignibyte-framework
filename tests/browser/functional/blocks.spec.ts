/**
 * A block, `YourTasks`: what a user has left to do, beside two pages, for
 * admins and editors. Who may not see it is sent nothing of it. It loads after its
 * page, and is read again every half minute.
 */

import { createUser, signIn } from '../account';
import { expect, test, type BrowserContext, type Page, type Request } from '../guard';

/** The block on a page. */
const block = (page: Page) => page.locator('[data-region="aside"] ul');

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
  expect(await answer.text()).not.toContain('Your tasks');
});

test('who may not see a block is sent nothing of it', async ({ page }) => {
  await busy(page);
  await page.goto('/reports');
  await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
  await expect(block(page)).toHaveCount(0);
  await expect(page.locator('[data-region="aside"]')).toBeHidden();
  const answer = await page.request.get('/reports');
  expect(await answer.text()).not.toContain('Your tasks');
  expect(await answer.text()).not.toContain('Order salt');
});

test('a block with nothing to show is not there', async ({ page }) => {
  await signIn(page, createUser('Nora', 'admin'));
  await page.goto('/reports');
  await expect(block(page)).toHaveCount(0);
});

/** Whether `request` asks for the block alone. */
const isPart = (request: Request) => request.headers()['tessera-targets'] === 'aside/your_tasks';

test('a page is sent before its block is read, and nothing moves when it arrives', async ({ page }) => {
  await busy(page, 'editor');
  const answer = await page.request.get('/reports');
  expect(await answer.text()).toContain('Show: Your tasks');
  expect(await answer.text()).not.toContain('Order salt');

  const place = page.locator('[data-block="your_tasks"]');
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  await page.route('/reports', async (route) => {
    if (isPart(route.request())) await held;
    await route.continue();
  });
  await page.goto('/reports');
  await expect(place.getByRole('link', { name: 'Show: Your tasks' })).toBeVisible();
  const before = await place.boundingBox();
  release();
  await expect(block(page).getByRole('link')).toHaveText(['Order salt']);
  expect(await place.boundingBox()).toEqual(before);
});

test('a block is read again alone, and what is typed on the page stays', async ({ page, context }) => {
  await busy(page, 'editor');
  await page.clock.install();
  await page.goto('/account');
  await expect(block(page).getByRole('link')).toHaveText(['Order salt']);
  await page.locator('[data-region="main"]').evaluate((main) => {
    main.append(Object.assign(document.createElement('textarea'), { ariaLabel: 'Kept' }));
  });
  await page.getByLabel('Kept').fill('half a thought');

  const other = await context.newPage();
  await other.goto('/tasks/create');
  await other.getByLabel('Title').fill('Call the plumber');
  await other.getByRole('button', { name: 'Create task' }).click();
  await expect(other).toHaveURL(/\/tasks\/\d+$/);
  await other.close();

  const asked = page.waitForRequest(isPart);
  await page.clock.fastForward('00:31');
  await asked;
  await expect(block(page).getByRole('link')).toHaveText(['Order salt', 'Call the plumber']);
  await expect(page.getByLabel('Kept')).toHaveValue('half a thought');
});

/** What `context` is answered when it asks `path` for the block alone, from the layout `layout`. */
async function part(context: BrowserContext, path: string, layout: string) {
  const headers = {
    'tessera-request': 'true',
    'tessera-protocol': '2',
    'tessera-targets': 'aside/your_tasks',
    'tessera-layout': layout,
  };
  const answer = await context.request.get(path, { headers });
  expect(answer.status(), `${path} from ${layout}`).toBe(200);
  return answer.text();
}

test('a part is sent to no one who may not see it', async ({ page, browser }) => {
  const layoutOf = async (one: Page) => (await one.locator('meta[name="tessera-layout"]').getAttribute('content')) ?? '';
  await busy(page, 'editor');
  const editors = await layoutOf(page);
  const sent = await part(page.context(), '/reports', editors);
  expect(sent.trim()).toMatch(/^<template data-target="aside\/your_tasks">/);
  expect(sent).toContain('Order salt');

  const other = await browser.newPage();
  await busy(other);
  // A user with no role is sent the region without the block, and from the page of another the whole page.
  for (const layout of [await layoutOf(other), editors]) {
    const plain = await part(other.context(), '/reports', layout);
    expect(plain).not.toContain('your_tasks');
    expect(plain).not.toContain('Order salt');
  }
  await other.close();

  const guest = await browser.newPage();
  const refused = await part(guest.context(), '/account', editors);
  expect(refused).not.toContain('your_tasks');
  await guest.close();
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  test('the link in its place opens the page with the block', async ({ page }) => {
    await busy(page, 'editor');
    await page.goto('/reports');
    await page.getByRole('link', { name: 'Show: Your tasks' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
    await expect(block(page).getByRole('link')).toHaveText(['Order salt']);
  });
});
