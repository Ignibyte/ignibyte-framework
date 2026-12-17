// The scenario `from-the-nav` of `product/capabilities/look-after-app.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('look-after-app/from-the-nav', {
    starts: [
        'an admin is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
        },
    ],
    steps: [
        [
            'follow the link to the upkeep',
            async ({ page }) => {
                await page.locator('[data-region="nav"]').getByRole('link', { name: 'Upkeep' }).click();
                await expect(page).toHaveURL(/\/upkeep$/);
            },
        ],
    ],
    outcome: [
        'the page is titled Upkeep',
        async ({ page }) => {
            await expect(page.getByRole('heading', { level: 1, name: 'Upkeep' })).toBeVisible();
            await expect(page).toHaveTitle(/Upkeep/);
        },
    ],
});
