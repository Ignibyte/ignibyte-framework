/**
 * How a field is called and shown, as its spec says: a label, an enum value's
 * label, a currency and a unit; and who is signed in, in the user menu.
 */

import { createUser, signIn } from '../account';
import { expect, test } from '../guard';

test('a field is called by its label, and a number has its unit, in thousands', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/parcels/create');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page.locator('#field-barcode-error')).toContainText('Barcode (EAN)');

  await page.getByLabel('Barcode (EAN)').fill('1236');
  await page.getByLabel('Year').fill('2020');
  await page.getByLabel('Weight').fill('1000');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page).toHaveURL(/\/parcels\/\d+$/);
  await expect(page.locator('[data-field="weight"]')).toHaveText('1,000.00 kg');
  // A year says nothing of itself, and stays as it is.
  await expect(page.locator('[data-field="year"]')).toHaveText('2020');
  await expect(page.locator('[data-field="state"]')).toHaveText('Not sent yet');
  await page.goto('/parcels');
  await expect(page.getByRole('columnheader', { name: 'Barcode (EAN)' })).toBeVisible();
  await expect(page.getByRole('cell', { name: '1,000.00 kg' })).toBeVisible();
});

test('the menu says who is signed in, on a phone too', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  const user = createUser('Grace', 'editor');
  await signIn(page, user);
  await page.goto('/reports');
  await page.locator('[data-region="header"]').getByRole('button', { name: 'Grace' }).click();
  const menu = page.locator('#user-menu');
  await expect(menu).toContainText('Grace');
  await expect(menu).toContainText(user.email);
  await expect(menu).toContainText('Editor');
});
