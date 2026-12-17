/**
 * The layout where the page kinds do not show it: what stands beside a page, and
 * on a phone its drawer and its menus open.
 */

import { createUser, openUserMenu, signIn } from '../account';
import { expect, expectAnswer, test } from '../guard';
import { SCHEMES } from '../pages';

const PHONE = { width: 390, height: 844 };

for (const colorScheme of SCHEMES) {
  test(`the wide page looks like its ${colorScheme} baseline`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await page.goto('/');
    await expect(page).toHaveScreenshot(`wide-${colorScheme}.png`);
  });

  test(`the phone's page, its drawer and its menus look like their ${colorScheme} baselines`, async ({ page }) => {
    await page.setViewportSize(PHONE);
    await page.emulateMedia({ colorScheme });
    await signIn(page, createUser('Vera'));
    await page.goto('/');
    const shot = (name: string) => expect(page).toHaveScreenshot(`phone-${name}-${colorScheme}.png`);
    await shot('page');
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await expect(page.locator('#nav')).toBeVisible();
    await shot('drawer');
    await page.keyboard.press('Escape');
    await openUserMenu(page);
    // The address is a new one each run.
    await page.getByText(/^vera-.*@example\.com$/).evaluate((one) => void (one.textContent = 'vera@example.com'));
    await shot('user-menu');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Theme' }).click();
    await expect(page.locator('#theme-menu')).toBeVisible();
    await shot('theme-menu');
  });
}

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  for (const colorScheme of SCHEMES) {
    test(`the page of a session that is gone looks like its ${colorScheme} baseline`, async ({ page, context }) => {
      await page.emulateMedia({ colorScheme });
      await signIn(page, createUser('Vera'));
      await context.clearCookies();
      expectAnswer('/sign-out', 419);
      await openUserMenu(page);
      await page.getByRole('button', { name: 'Sign out' }).click();
      await expect(page.getByRole('heading', { level: 1, name: 'This page has expired' })).toBeVisible();
      await expect(page).toHaveScreenshot(`expired-${colorScheme}.png`);
    });
  }
});
