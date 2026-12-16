// The scenario `a-reader-posts` of `product/capabilities/post-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';

scenario('post-announcement/a-reader-posts', {
    starts: [
        'a user with no role has an announcement open',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'editor'));
            await page.goto('/announcements/create');
            await page.getByLabel('Title').fill('Read this');
            await page.getByRole('button', { name: 'Create announcement' }).click();
            await expect(page).toHaveURL(/\/announcements\/\d+$/);
            const path = new URL(page.url()).pathname;
            await signOut(page);
            await signIn(page, createUser('Grace'));
            await page.goto(path);
            await expect(page.locator('[data-region="main"]')).toContainText('Read this');
        },
    ],
    steps: [
        [
            'look for a way to change it',
            async ({ page }) => {
                await expect(page.getByRole('link', { name: 'Edit' })).toHaveCount(0);
                await expect(page.getByRole('button', { name: 'Delete' })).toHaveCount(0);
            },
        ],
        [
            'open the form by its address',
            async ({ page }) => {
                expectAnswer('/announcements/create', 403);
                await page.goto('/announcements/create');
            },
        ],
    ],
    outcome: [
        'nothing offers a change, and the form answers that it is not theirs',
        async ({ page }) => {
            await expect(page.getByLabel('Title')).toHaveCount(0);
            await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
            await page.goto('/announcements');
            await expect(page.getByRole('link', { name: 'New announcement' })).toHaveCount(0);
        },
    ],
});
