// The scenario `at-the-end` of `product/capabilities/hand-over.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('hand-over/at-the-end', {
    starts: [
        'an editor is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'editor'));
        },
    ],
    steps: [
        [
            "send a summary from the nav's link",
            async ({ page }) => {
                await page.locator('[data-region="nav"]').getByRole('link', { name: 'Handover' }).click();
                await page.getByLabel('Summary').fill('The yard is flooded.');
                await page.getByRole('button', { name: 'Send' }).click();
            },
        ],
    ],
    outcome: [
        'the form is taken and the home page opens',
        async ({ page }) => {
            await expect(page).toHaveURL(/:\d+\/$/);
        },
    ],
});
