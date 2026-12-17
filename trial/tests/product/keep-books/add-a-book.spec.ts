// The scenario `add-a-book` of `product/capabilities/keep-books.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('keep-books/add-a-book', {
    starts: [
        '/books',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await page.goto('/books');
        },
    ],
    steps: [
        [
            'add a book',
            async ({ page }) => {
                await page.getByRole('link', { name: 'New book' }).click();
                await page.getByLabel('Title').fill('Emma');
                await page.getByLabel('Author').fill('Jane Austen');
                await page.getByRole('button', { name: 'Create book' }).click();
                await expect(page).toHaveURL(/\/books\/\d+$/);
            },
        ],
        [
            'open it from the list',
            async ({ page }) => {
                await page.goto('/books');
                await page.getByRole('link', { name: 'Emma' }).click();
                await expect(page).toHaveURL(/\/books\/\d+$/);
            },
        ],
    ],
    outcome: [
        'its page has the title and the author',
        async ({ page }) => {
            await expect(page.locator('[data-field="title"]')).toHaveText('Emma');
            await expect(page.locator('[data-field="author"]')).toHaveText('Jane Austen');
        },
    ],
});
