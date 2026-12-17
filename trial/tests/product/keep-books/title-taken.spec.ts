// The scenario `title-taken` of `product/capabilities/keep-books.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

/** Adds a book through the form, and returns its page's path. */
async function add(page: Page, title: string): Promise<string> {
    await page.goto('/books/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Author').fill('Jane Austen');
    await page.getByRole('button', { name: 'Create book' }).click();
    await expect(page).toHaveURL(/\/books\/\d+$/);
    return new URL(page.url()).pathname;
}

scenario('keep-books/title-taken', {
    starts: [
        'the user has a book of that title',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await add(page, 'Emma');
        },
    ],
    steps: [
        [
            'add another of the same title',
            async ({ page }) => {
                await page.goto('/books/create');
                await page.getByLabel('Title').fill('Emma');
                await page.getByLabel('Author').fill('Somebody else');
                await page.getByRole('button', { name: 'Create book' }).click();
            },
        ],
    ],
    outcome: [
        'the form says the title is taken',
        async ({ page }) => {
            await expect(page.getByLabel('Title')).toHaveAccessibleDescription('The title has already been taken.');
        },
    ],
});
