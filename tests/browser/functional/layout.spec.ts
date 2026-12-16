/**
 * The app's layout: its nav in groups with the open page marked, and on a
 * phone the same nav in a drawer that keeps the focus.
 */

import { createUser, signIn, type User } from '../account';
import { checkRegions, expect, test, type Page } from '../guard';

const PHONE = { width: 390, height: 844 };

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

test('the nav has its groups, and marks the page that is open or holds it', async ({ page }) => {
  await signIn(page, ada);
  const nav = page.locator('[data-region="nav"]');
  await expect(nav.getByRole('list', { name: 'Library' }).getByRole('link')).toHaveText(['Books', 'Loans']);
  await expect(nav.getByRole('list', { name: 'Insight' }).getByRole('link')).toHaveText(['Open tasks', 'Reports']);
  await expect(nav.locator('[aria-current]'), 'the account is in no nav').toHaveCount(0);
  for (const path of ['/tasks', '/tasks/create', '/tasks?search=x']) {
    await page.goto(path);
    await expect(nav.locator('[aria-current="page"]'), path).toHaveText('Tasks');
  }
  await page.goto('/');
  await expect(nav.locator('[aria-current="page"]')).toHaveText('Home');
});

test('the header says the title, which is the one heading of its level', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  const title = page.getByRole('heading', { level: 1 });
  await expect(title).toHaveCount(1);
  await expect(page.locator('[data-region="header"]')).toContainText(await title.innerText());
});

test('the first Tab offers to skip to the content', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await page.keyboard.press('Tab');
  const skip = page.getByRole('link', { name: 'Skip to the content' });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-region="main"]')).toBeFocused();
});

test.describe('on a phone', () => {
  test.use({ viewport: PHONE });

  /** Whether what has the focus is in the open drawer. */
  const isInside = (page: Page) =>
    page.evaluate(() => document.activeElement?.closest('[role="dialog"]') !== null);

  test('the nav is a drawer, which keeps the focus until Escape gives it back', async ({ page }) => {
    await signIn(page, ada);
    const button = page.getByRole('button', { name: 'Open the menu' });
    const drawer = page.getByRole('dialog');
    await expect(drawer).toHaveCount(0);
    await expect(page.locator('[data-region="nav"]')).toBeHidden();
    await button.press('Enter');
    await expect(drawer).toBeVisible();
    for (let tab = 0; tab < 30; tab += 1) {
      await page.keyboard.press('Tab');
      expect(await isInside(page), `the focus after Tab ${tab + 1}`).toBe(true);
    }
    for (let tab = 0; tab < 10; tab += 1) {
      await page.keyboard.press('Shift+Tab');
      expect(await isInside(page), `the focus after Shift+Tab ${tab + 1}`).toBe(true);
    }
    await page.keyboard.press('Escape');
    await expect(drawer).toHaveCount(0);
    await expect(button).toBeFocused();
    await button.click();
    await drawer.getByRole('button', { name: 'Close' }).click();
    await expect(drawer).toHaveCount(0);
    await checkRegions(page);
  });

  test('a link of the drawer opens its page and closes it', async ({ page }) => {
    await signIn(page, ada);
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await page.getByRole('dialog').getByRole('link', { name: 'Books' }).click();
    await expect(page).toHaveURL(/\/books$/);
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });

  test('a screen that grows wide has no drawer, and a page that answers', async ({ page }) => {
    await signIn(page, ada);
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await page.setViewportSize({ width: 1280, height: 800 });
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.locator('[data-region="nav"]').getByRole('link', { name: 'Notes' }).click();
    await expect(page).toHaveURL(/\/notes$/);
  });

  test('no page kind is wider than the phone', async ({ page }) => {
    await signIn(page, ada);
    for (const path of ['/', '/account', '/reports', '/notes', '/notes/create', '/tasks/create', '/open-tasks', '/overview', '/feedback']) {
      await page.goto(path);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      expect(over, `how far ${path} reaches past the screen`).toBeLessThanOrEqual(0);
    }
  });
});
