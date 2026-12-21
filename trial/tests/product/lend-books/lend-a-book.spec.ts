// The scenario `lend-a-book` of `product/capabilities/lend-books.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { createBook, createLoan } from '../pages';
import { scenario } from '../scenario';

/** Adds a book through the form */
async function add(page: Page, title: string): Promise<void> {
    await createBook(page, { title, author: 'Jane Austen' });
}

/** Lends the book `title` to Grace through the form. */
async function lend(page: Page, title: string): Promise<void> {
    await createLoan(page, { borrower: 'Grace', book_id: title, due_at: '2027-01-15T09:30' });
}

scenario('lend-books/lend-a-book', {
    starts: [
        'the user has a book',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await add(page, 'Emma');
        },
    ],
    steps: [
        [
            'lend it to a person with a due date',
            async ({ page }) => {
                await lend(page, 'Emma');
            },
        ],
    ],
    outcome: [
        "the loan's page has the book, the borrower and the date",
        async ({ page }) => {
            await expect(page.locator('[data-field="book_id"]')).toHaveText('Emma');
            await expect(page.locator('[data-field="borrower"]')).toHaveText('Grace');
            await expect(page.locator('[data-field="due_at"]')).toContainText('2027');
        },
    ],
});
