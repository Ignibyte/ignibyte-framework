// The scenario `in-order` of `product/capabilities/log-parcel.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

/** Logs a parcel with `barcode`, and lands on its page. */
async function log(page: Page, barcode: string): Promise<void> {
    await page.goto('/parcels/create');
    await page.getByLabel('Barcode').fill(barcode);
    await page.getByLabel('Year').fill('2020');
    await page.getByLabel('Weight').fill('1.5');
    await page.getByRole('button', { name: 'Create parcel' }).click();
    await expect(page).toHaveURL(/\/parcels\/\d+$/);
}

/** The number the row of the list with `barcode` has. */
async function numberOf(page: Page, barcode: string): Promise<number> {
    const row = page.getByRole('row').filter({ hasText: barcode });
    const shown = await row.getByText(/^P-\d{5,}$/).textContent();

    return Number(shown?.replace('P-', ''));
}

scenario('log-parcel/in-order', {
    starts: [
        'a user is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
        },
    ],
    steps: [
        ['log a parcel', async ({ page }) => log(page, '1236')],
        ['log another', async ({ page }) => log(page, '4442')],
    ],
    outcome: [
        'the second has the number after the first',
        async ({ page }) => {
            await page.goto('/parcels');
            const first = await numberOf(page, '1236');
            // Another scenario may have taken a number between the two.
            expect(await numberOf(page, '4442')).toBeGreaterThan(first);
        },
    ],
});
