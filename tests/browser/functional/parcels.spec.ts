/**
 * The rules a field's spec names, held at the form: each refusal is at its
 * field with the value kept, and what the app sets is on no form.
 */

import { createUser, signIn } from '../account';
import { expect, test } from '../guard';

/** The year the server is in. */
const YEAR = new Date().getUTCFullYear();

test('each rule of a field refuses a value at its field, and keeps it', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/parcels/create');
  await page.getByLabel('Barcode').fill('1235');
  await page.getByLabel('Year').fill(String(YEAR + 2));
  await page.getByLabel('Weight').fill('1000.01');
  await page.getByRole('button', { name: 'Create parcel' }).click();

  await expect(page.locator('#field-barcode-error')).toContainText('does not add up');
  await expect(page.locator('#field-year-error')).toContainText(`must not be greater than ${YEAR + 1}`);
  await expect(page.locator('#field-weight-error')).toContainText('must not be greater than 1000');
  await expect(page.getByLabel('Barcode')).toHaveValue('1235');
  await expect(page.getByLabel('Year')).toHaveValue(String(YEAR + 2));
  await expect(page.getByLabel('Weight')).toHaveValue('1000.01');

  await page.getByLabel('Barcode').fill('12-6');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page.locator('#field-barcode-error')).toContainText('format is invalid');
});

test('a field another makes necessary is asked for, and an email is an address', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/parcels/create');
  const email = page.getByLabel('Email');
  const create = page.getByRole('button', { name: 'Create parcel' });
  const refusal = page.locator('#field-email-error');
  await expect(email).toHaveAttribute('type', 'email');
  await expect(email).toHaveAccessibleDescription('Needed when Handover is At the door.');
  await page.getByLabel('Barcode').fill('1236');
  await page.getByLabel('Year').fill(String(YEAR));
  await page.getByLabel('Weight').fill('1');

  await page.getByLabel('Handover').selectOption('At the door');
  await create.click();
  await expect(refusal).toContainText('field is required when');
  await email.fill('not an address');
  await create.click();
  await expect(refusal).toContainText('must be a valid email address');
  await expect(email).toHaveValue('not an address');

  await email.fill('');
  await page.getByLabel('Handover').selectOption('At the desk');
  await create.click();
  await expect(page).toHaveURL(/\/parcels\/\d+$/);
});

test('what the app sets is shown, and no form has it', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  await page.goto('/parcels/create');
  for (const label of ['Number', 'Ticket', 'State', 'Sent at']) {
    await expect(page.getByLabel(label, { exact: true })).toHaveCount(0);
  }
  await page.getByLabel('Barcode').fill('1236');
  await page.getByLabel('Email').fill('Ada@EXAMPLE.com');
  await page.getByLabel('Year').fill(String(YEAR + 1));
  await page.getByLabel('Weight').fill('0.01');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page).toHaveURL(/\/parcels\/\d+$/);
  const main = page.locator('[data-region="main"]');
  await expect(main).toContainText(/P-\d{5}/);
  await expect(main).toContainText('ada@example.com');
  await expect(main).toContainText('Not sent yet');

  await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
  await expect(page.getByLabel('Barcode')).toHaveValue('1236');
  await expect(page.getByLabel('State', { exact: true })).toHaveCount(0);
});
