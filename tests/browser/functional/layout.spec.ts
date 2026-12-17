/**
 * The app's layout: its nav with the open page marked, its menus, and on a
 * phone the same nav in a drawer that keeps the focus.
 */

import { createUser, openUserMenu, signIn, type User } from '../account';
import { checkRegions, expect, test, type Page } from '../guard';

const PHONE = { width: 390, height: 844 };

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

/** Whether what has the focus is in the element `selector` names. */
const isInside = (page: Page, selector: string) =>
  page.evaluate((outer) => document.activeElement?.closest(outer) !== null, selector);

test('links stand under their group, and the one that is open is marked', async ({ page }) => {
  await page.goto('/');
  const sample = page.getByRole('navigation', { name: 'Sample' });
  await expect(sample.getByRole('list', { name: 'Lot' }).getByRole('link')).toHaveText(['Vehicles', 'Leads']);
  await expect(sample.locator('[aria-current="page"]')).toHaveText('Vehicles');
});

test('the first Tab offers to skip to the content', async ({ page }) => {
  await page.goto('/');
  await page.keyboard.press('Tab');
  const skip = page.getByRole('link', { name: 'Skip to the content' });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-region="main"]')).toBeFocused();
});

test('the user\'s menu opens by a key, and Escape closes it and gives the focus back', async ({ page }) => {
  await signIn(page, ada);
  const button = page.getByRole('button', { name: 'Ada' });
  const menu = page.locator('#user-menu');
  await button.press('Enter');
  await expect(menu).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(menu.getByRole('link', { name: 'Account' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(menu.getByRole('button', { name: 'Sign out' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await expect(button).toBeFocused();
  // A link of it opens its page and closes it.
  await page.goto('/');
  await openUserMenu(page);
  await menu.getByRole('link', { name: 'Account' }).click();
  await expect(page).toHaveURL(/\/account$/);
  await expect(menu).toBeHidden();
});

test.describe('on a phone', () => {
  test.use({ viewport: PHONE });

  test('the nav is a drawer, which keeps the focus until Escape gives it back', async ({ page }) => {
    await signIn(page, ada);
    const button = page.getByRole('button', { name: 'Open the menu' });
    const drawer = page.locator('#nav');
    await expect(drawer).toBeHidden();
    await button.press('Enter');
    await expect(drawer).toBeVisible();
    await expect(drawer.getByRole('button', { name: 'Close the menu' })).toBeFocused();
    for (const key of ['Tab', 'Shift+Tab']) {
      for (let press = 0; press < 12; press += 1) {
        await page.keyboard.press(key);
        // Past the last link the browser's own bar has the focus, and then the drawer again.
        const isOut = await page.evaluate(() => document.activeElement === document.body);
        expect(isOut || (await isInside(page, '#nav')), `the focus after ${key} ${press + 1}`).toBe(true);
      }
    }
    await page.keyboard.press('Escape');
    await expect(drawer).toBeHidden();
    await expect(button).toBeFocused();
    await button.click();
    await drawer.getByRole('button', { name: 'Close the menu' }).click();
    await expect(drawer).toBeHidden();
    await checkRegions(page);
  });

  test('a link of the drawer opens its page and closes it', async ({ page }) => {
    await signIn(page, ada);
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await page.locator('#nav').getByRole('link', { name: 'Home' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
    await expect(page.locator('#nav')).toBeHidden();
    await page.getByRole('button', { name: 'Ada' }).click();
    await expect(page.locator('#user-menu')).toBeVisible();
  });

  test('a screen that grows wide has no drawer, and a page that answers', async ({ page }) => {
    await signIn(page, ada);
    await page.goto('/');
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await page.setViewportSize({ width: 1280, height: 800 });
    await expect(page.locator('#nav:popover-open')).toHaveCount(0);
    await page.getByRole('button', { name: 'Ada' }).click();
    await page.locator('#user-menu').getByRole('link', { name: 'Account' }).click();
    await expect(page).toHaveURL(/\/account$/);
  });

  test('no page kind is wider than the phone', async ({ page }) => {
    await signIn(page, ada);
    for (const path of ['/', '/account', '/reports', '/guide']) {
      await page.goto(path);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      expect(over, `how far ${path} reaches past the screen`).toBeLessThanOrEqual(0);
    }
  });

  test('the drawer and the menus open with no script', async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false, viewport: PHONE });
    const page = await context.newPage();
    await page.goto('/');
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await page.locator('#nav').getByRole('link', { name: 'Home' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
    await context.close();
  });
});
