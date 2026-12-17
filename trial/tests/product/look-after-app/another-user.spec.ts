// The scenario `another-user` of `product/capabilities/look-after-app.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';

scenario('look-after-app/another-user', {
    starts: [
        'a user with no role is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
        },
    ],
    steps: [
        [
            'ask for the page by its address',
            async ({ page }) => {
                expectAnswer('/upkeep', 403);
                const answer = await page.goto('/upkeep');
                expect(answer?.status()).toBe(403);
            },
        ],
    ],
    outcome: [
        'the answer is 403, and the nav has no link to it',
        async ({ page }) => {
            await expect(page.getByRole('heading', { level: 1, name: '403' })).toBeVisible();
            const nav = page.locator('[data-region="nav"]');
            await expect(nav.getByRole('link', { name: 'Reports' })).toBeVisible();
            await expect(nav.getByRole('link', { name: 'Upkeep' })).toHaveCount(0);
        },
    ],
});
