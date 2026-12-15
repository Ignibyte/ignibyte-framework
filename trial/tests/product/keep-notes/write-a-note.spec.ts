// The scenario `write-a-note` of `product/capabilities/keep-notes.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('keep-notes/write-a-note', {
    starts: [
        '/notes',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await page.goto('/notes');
        },
    ],
    steps: [
        [
            'write a note',
            async ({ page }) => {
                await page.getByRole('link', { name: 'New note' }).click();
                await page.getByLabel('Title').fill('Groceries');
                await page.getByLabel('Body').fill('Eggs and bread');
                await page.getByRole('button', { name: 'Create note' }).click();
                await expect(page).toHaveURL(/\/notes\/\d+$/);
            },
        ],
        [
            'search the list for it',
            async ({ page }) => {
                await page.goto('/notes');
                await page.getByRole('searchbox', { name: 'Search' }).fill('bread');
                await page.getByRole('button', { name: 'Search' }).click();
                await expect(page).toHaveURL(/search=bread$/);
                await page.getByRole('link', { name: 'Groceries' }).click();
            },
        ],
        [
            'change its title',
            async ({ page }) => {
                await page.getByRole('link', { name: 'Edit' }).click();
                await page.getByLabel('Title').fill('Shopping');
                await page.getByRole('button', { name: 'Save note' }).click();
                await expect(page.locator('[data-field="title"]')).toHaveText('Shopping');
            },
        ],
        [
            'delete it',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Delete' }).click();
                await expect(page).toHaveURL(/\/notes$/);
            },
        ],
    ],
    outcome: [
        'the list no longer has the note',
        async ({ page }) => {
            await expect(page.getByRole('heading', { level: 1, name: 'Notes' })).toBeVisible();
            await expect(page.getByRole('link', { name: 'Shopping' })).toHaveCount(0);
        },
    ],
});
