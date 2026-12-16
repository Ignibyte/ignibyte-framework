// The scenario `an-urgent-one` of `product/capabilities/post-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('post-announcement/an-urgent-one', {
    starts: [
        'an editor is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'editor'));
        },
    ],
    steps: [
        [
            'post an announcement as urgent',
            async ({ page }) => {
                await page.goto('/announcements/create');
                await page.getByLabel('Title').fill('The yard floods');
                await page.getByLabel('Urgent').check();
                await page.getByRole('button', { name: 'Create announcement' }).click();
                await expect(page).toHaveURL(/\/announcements\/\d+$/);
            },
        ],
        [
            'mend its title',
            async ({ page }) => {
                await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
                await page.getByLabel('Title').fill('The yard is flooded');
                await page.getByRole('button', { name: 'Save' }).click();
                await expect(page).toHaveURL(/\/announcements\/\d+$/);
            },
        ],
    ],
    outcome: [
        'it is among the urgent announcements, with the new title',
        async ({ page }) => {
            await page.locator('[data-region="nav"]').getByRole('link', { name: 'Urgent announcements' }).click();
            await expect(page.locator('[data-region="main"]')).toContainText('The yard is flooded');
        },
    ],
});
