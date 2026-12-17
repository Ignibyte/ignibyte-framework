/**
 * The layout where the page kinds do not show it: on a phone, its drawer and
 * its menus open, and some kinds drawn dark.
 */

import { createUser, signIn } from '../account';
import { expect, test } from '../guard';
import { KINDS } from '../pages';

const DARK = ['home', 'sign-in-refused', 'list-every-type', 'show-every-type', 'create-refused', 'delete-refused', 'page-from-draft'];
const PHONE = { width: 390, height: 844 };

for (const kind of KINDS.filter(({ name }) => DARK.includes(name))) {
  test(`${kind.name} looks like its dark baseline`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await kind.open(page);
    await expect(page).toHaveScreenshot(`dark-${kind.name}.png`, { fullPage: true, mask: kind.masked?.(page) });
  });
}

for (const colorScheme of ['light', 'dark'] as const) {
  test(`the phone's page, its drawer and its menus look like their ${colorScheme} baselines`, async ({ page }) => {
    await page.setViewportSize(PHONE);
    await page.emulateMedia({ colorScheme });
    await signIn(page, createUser('Vera'));
    await page.goto('/reports');
    const shot = (name: string) => expect(page).toHaveScreenshot(`phone-${name}-${colorScheme}.png`);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await shot('page');
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await shot('drawer');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Vera' }).click();
    await expect(page.getByRole('menuitem', { name: 'Sign out' })).toBeVisible();
    // The address is a new one each run, and the menu is as wide as it.
    await page.getByText(/^vera-.*@example\.com$/).evaluate((one) => void (one.textContent = 'vera@example.com'));
    await shot('user-menu');
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Theme' }).click();
    await expect(page.getByRole('menuitemradio', { name: 'System' })).toBeVisible();
    await shot('theme-menu');
  });
}
