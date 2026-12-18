// The scenario `renamed` of `product/capabilities/set-business.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('set-business/renamed', {
    starts: [
        "an admin on the settings' form",
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
            await page.goto('/settings/edit');
        },
    ],
    steps: [
        [
            'rename the business',
            async ({ page }) => {
                await page.getByLabel('Name').fill('Corner Shop');
                await page.getByRole('button', { name: 'Save settings' }).click();
                await expect(page).toHaveURL(/\/settings$/);
            },
        ],
    ],
    outcome: [
        'the reports page and the notice say the new name',
        async ({ page }) => {
            await page.goto('/reports');
            await expect(page.getByText('Nothing is here yet for Corner Shop.')).toBeVisible();
            await expect(page.getByText('Corner Shop is tried out here')).toBeVisible();
        },
    ],
});
