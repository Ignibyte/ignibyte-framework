// The scenario `a-wrong-digit` of `product/capabilities/log-parcel.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('log-parcel/a-wrong-digit', {
    starts: [
        'a user is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
        },
    ],
    steps: [
        [
            'log a parcel with a wrong digit in its barcode',
            async ({ page }) => {
                await page.goto('/parcels/create');
                await page.getByLabel('Barcode').fill('1235');
                await page.getByLabel('Email').fill('Grace@Example.com');
                await page.getByLabel('Year').fill('2020');
                await page.getByLabel('Weight').fill('1.5');
                await page.getByRole('button', { name: 'Create parcel' }).click();
                await expect(page.locator('#field-barcode-error')).toContainText('does not add up');
            },
        ],
        [
            'mend the digit',
            async ({ page }) => {
                await page.getByLabel('Barcode').fill('1236');
                await page.getByRole('button', { name: 'Create parcel' }).click();
                await expect(page).toHaveURL(/\/parcels\/\d+$/);
            },
        ],
    ],
    outcome: [
        'the parcel is logged, with what was typed before',
        async ({ page }) => {
            const main = page.locator('[data-region="main"]');
            await expect(main).toContainText('1236');
            await expect(main).toContainText('grace@example.com');
            await expect(main).toContainText('2020');
        },
    ],
});
