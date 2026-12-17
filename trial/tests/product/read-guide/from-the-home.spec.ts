// The scenario `from-the-home` of `product/capabilities/read-guide.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';

scenario('read-guide/from-the-home', {
    starts: [
        '/',
        async ({ page }) => {
            await page.goto('/');
        },
    ],
    steps: [
        [
            'follow the link that says how it works',
            async ({ page }) => {
                await page.getByRole('link', { name: 'How it works' }).click();
                await expect(page).toHaveURL(/\/guide$/);
            },
        ],
    ],
    outcome: [
        'the page says what to do first, and what everybody should know',
        async ({ page }) => {
            const main = page.getByRole('main');
            await expect(main.getByRole('heading', { name: 'First' })).toBeVisible();
            await expect(main.getByText('what is written may be gone tomorrow')).toBeVisible();
        },
    ],
});
