// The scenario `no-message` of `product/capabilities/give-feedback.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';

scenario('give-feedback/no-message', {
    starts: [
        '/feedback',
        async ({ page }) => {
            await page.goto('/feedback');
        },
    ],
    steps: [
        [
            'send the form with no message',
            async ({ page }) => {
                await page.getByLabel('Email').fill('ada@example.com');
                await page.getByRole('button', { name: 'Send' }).click();
            },
        ],
    ],
    outcome: [
        'the form says the message is missing',
        async ({ page }) => {
            await expect(page.getByLabel('Message')).toHaveAccessibleDescription('The message field is required.');
            await expect(page).toHaveURL(/\/feedback$/);
        },
    ],
});
