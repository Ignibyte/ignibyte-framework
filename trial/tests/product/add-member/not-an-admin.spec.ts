// The scenario `not-an-admin` of `product/capabilities/add-member.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';

scenario('add-member/not-an-admin', {
    starts: [
        'an editor is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Grace', 'editor'));
        },
    ],
    steps: [
        [
            'look for the staff page in the nav',
            async ({ page }) => {
                const nav = page.locator('[data-region="nav"]');
                await expect(nav.getByRole('link', { name: 'Announcements', exact: true })).toBeVisible();
                await expect(nav.getByRole('link', { name: 'Staff' })).toHaveCount(0);
            },
        ],
        [
            'open it by its address',
            async ({ page }) => {
                expectAnswer('/staff', 403);
                await page.goto('/staff');
            },
        ],
    ],
    outcome: [
        'nothing leads to it, and it answers that it is not theirs',
        async ({ page }) => {
            await expect(page.locator('[data-slot="form-view"]')).toHaveCount(0);
            await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        },
    ],
});
