// The scenario `send-feedback` of `product/capabilities/give-feedback.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';

scenario('give-feedback/send-feedback', {
    starts: [
        '/feedback',
        async ({ page }) => {
            await page.goto('/feedback');
        },
    ],
    steps: [
        [
            'fill the form in',
            async ({ page }) => {
                await page.getByLabel('Email').fill('ada@example.com');
                await page.getByLabel('Message').fill('It works.');
                await page.getByLabel('Seen at').fill('2027-01-15T09:30');
            },
        ],
        [
            'send it',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Send' }).click();
            },
        ],
    ],
    outcome: [
        'the visitor is back at the home page',
        async ({ page }) => {
            await expect(page).toHaveURL(/:\d+\/$/);
        },
    ],
});
