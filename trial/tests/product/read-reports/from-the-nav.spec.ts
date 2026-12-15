// The scenario `from-the-nav` of `product/capabilities/read-reports.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('read-reports/from-the-nav', {
    starts: [
        'the user is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
        },
    ],
    steps: [
        [
            'follow the link in the nav',
            async ({ page }) => {
                await page.locator('[data-region="nav"]').getByRole('link', { name: 'Reports' }).click();
                await expect(page).toHaveURL(/\/reports$/);
            },
        ],
    ],
    outcome: [
        'the page is titled Reports',
        async ({ page }) => {
            await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
            await expect(page).toHaveTitle(/Reports/);
        },
    ],
});
