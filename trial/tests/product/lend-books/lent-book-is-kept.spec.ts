// The scenario `lent-book-is-kept` of `product/capabilities/lend-books.toml`. This file is the app's: it was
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

/** Lends the book `title` to Grace through the form. */
async function lend(page: Page, title: string): Promise<void> {
    await page.goto('/loans/create');
    await page.getByLabel('Borrower').fill('Grace');
    await page.getByLabel('Book').selectOption({ label: title });
    await page.getByLabel('Due at').fill('2027-01-15T09:30');
    await page.getByRole('button', { name: 'Create loan' }).click();
    await expect(page).toHaveURL(/\/loans\/\d+$/);
}

let book = '';

scenario('lend-books/lent-book-is-kept', {
    starts: [
        'a book is lent',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            book = await add(page, 'Emma');
            await lend(page, 'Emma');
        },
    ],
    steps: [
        [
            'delete the book',
            async ({ page }) => {
                await page.goto(book);
                await page.getByRole('button', { name: 'Delete' }).click();
            },
        ],
    ],
    outcome: [
        'the book is still there, and its page says why',
        async ({ page }) => {
            await expect(page.getByRole('alert')).toHaveText('Other rows refer to this book, so it was not deleted.');
            await page.goto(book);
            await expect(page.locator('[data-field="title"]')).toHaveText('Emma');
        },
    ],
});
