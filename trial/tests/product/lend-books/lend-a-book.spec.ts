// The scenario `lend-a-book` of `product/capabilities/lend-books.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

/** Adds a book through the form */
async function add(page: Page, title: string): Promise<void> {
    await page.goto('/books/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Author').fill('Jane Austen');
    await page.getByRole('button', { name: 'Create book' }).click();
    await expect(page).toHaveURL(/\/books\/\d+$/);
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
