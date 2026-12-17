// The scenario `as-a-guest` of `product/capabilities/open-home.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';

scenario('open-home/as-a-guest', {
    starts: [
        '/',
        async ({ page }) => {
            await page.goto('/');
        },
    ],
    steps: [
        [
            'open the home page',
            async ({ page }) => {
                await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
            },
        ],
    ],
    outcome: [
        "the page has the app's name and a link to sign in",
        async ({ page }) => {
            const header = page.locator('[data-region="header"]');
            await expect(page.getByRole('link', { name: 'Ignibyte Trial' })).toBeVisible();
            await expect(header.getByRole('link', { name: 'Sign in' })).toBeVisible();
        },
    ],
});
