// The scenario `send-parcel` of `product/capabilities/send-parcel.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';
import { shown } from '../shared';

scenario('send-parcel/send-parcel', {
    starts: [
        'a user has logged a parcel',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await page.goto('/parcels/create');
            await page.getByLabel('Barcode').fill('1236');
            await page.getByLabel('Year').fill('2020');
            await page.getByLabel('Weight').fill('1.5');
            await page.getByRole('button', { name: 'Create parcel' }).click();
            await expect(shown(page, 'state')).toHaveText('Not sent yet');
        },
    ],
    steps: [['send it from its page', async ({ page }) => page.getByRole('button', { name: 'Send parcel' }).click()]],
    outcome: [
        'its page says it was sent and when, and offers to send it no more',
        async ({ page }) => {
            await expect(shown(page, 'state')).toHaveText('Sent');
            await expect(shown(page, 'sent_at')).toContainText(String(new Date().getUTCFullYear()));
            await expect(page.getByRole('button', { name: 'Send parcel' })).toHaveCount(0);
        },
    ],
});
