/**
 * What opens, what is chosen and what is switched, by the keyboard and with
 * scripts off: the library's menu, tooltip, dialog, confirm, tabs and switch.
 */

import { report, scan } from '../audit';
import { expect, test, type Page } from '../guard';
import { SCHEMES } from '../pages';

/** Each button that opens something, and what shows once it has. */
const OPENERS = [
  { button: 'Export', shows: 'As a table' },
  { button: 'More', shows: 'Copy' },
  { button: 'About the price', shows: 'It is what the buyer pays, with the fees.' },
  { button: 'See the terms', shows: 'A vehicle may be brought back within three days.' },
  { button: 'Scrap it', shows: 'It is taken out of the stock for good.' },
] as const;

/** The gallery's button that says `name`, among those that open something. */
const opener = (page: Page, name: string) =>
  page.locator('#sample-openers').getByRole('button', { name, exact: true }).first();

test.describe('with scripts off', () => {
  test.use({ javaScriptEnabled: false });

  for (const { button, shows } of OPENERS) {
    test(`\`${button}\` opens by Enter, and Escape closes it and goes back`, async ({ page }) => {
      await page.goto('/');
      const says = page.locator('#sample-openers').getByText(shows, { exact: true });
      await expect(says).toBeHidden();
      await opener(page, button).focus();
      await page.keyboard.press('Enter');
      await expect(says).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(says).toBeHidden();
      await expect(opener(page, button)).toBeFocused();
    });
  }

  test('the arrows go from tab to tab, and one part shows at a time', async ({ page }) => {
    await page.goto('/');
    const tabs = page.getByRole('group', { name: 'The vehicle' });
    await expect(tabs.getByText('One owner.')).toBeVisible();
    await expect(tabs.getByText('None yet.')).toBeHidden();
    await tabs.getByRole('radio', { name: 'History' }).focus();
    await page.keyboard.press('ArrowRight');
    await expect(tabs.getByRole('radio', { name: 'Photos' })).toBeChecked();
    await expect(tabs.getByText('None yet.')).toBeVisible();
    await expect(tabs.getByText('One owner.')).toBeHidden();
  });

  test('a space turns the switch', async ({ page }) => {
    await page.goto('/');
    const mail = page.getByRole('switch', { name: 'Mail me' });
    await expect(mail).not.toBeChecked();
    await mail.focus();
    await page.keyboard.press('Space');
    await expect(mail).toBeChecked();
  });

  test('a confirm does nothing until it is answered', async ({ page }) => {
    await page.goto('/');
    await opener(page, 'Scrap it').click();
    const asks = page.getByRole('alertdialog', { name: 'Scrap this vehicle?' });
    await expect(asks).toBeVisible();
    await asks.getByRole('button', { name: 'Cancel' }).click();
    await expect(asks).toBeHidden();
    expect(new URL(page.url()).pathname).toBe('/');
  });
});

for (const colorScheme of SCHEMES) {
  test(`what opens has no violation while it is open, drawn ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    // As tall as the page, so that nothing stands half under the header.
    await page.setViewportSize({ width: 1280, height: 5000 });
    await page.goto('/');
    for (const { button, shows } of OPENERS) {
      await opener(page, button).click();
      await expect(page.locator('#sample-openers').getByText(shows, { exact: true })).toBeVisible();
      expect.soft(report(button, await scan(page))).toEqual([]);
      await page.keyboard.press('Escape');
    }
  });
}

test('what opens stands by its button, inside the window', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await opener(page, 'Export').click();
  const box = await page.locator('#menu-export').boundingBox();
  const from = await opener(page, 'Export').boundingBox();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(390);
  expect(Math.min(Math.abs(box!.y - (from!.y + from!.height)), Math.abs(box!.y + box!.height - from!.y))).toBeLessThan(12);
});
