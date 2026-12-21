// The scenario `a-books-loans` of `product/capabilities/lend-books.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

/** The address of each book's page, by its title. */
const books = new Map<string, string>();

/** What the loans heading leads: the list of a book's loans. */
const loans = (page: Page) => page.locator('[data-slot="referred"]');

/** Adds the book `title` through the form, and keeps its address. */
async function add(page: Page, title: string): Promise<void> {
    await page.goto('/books/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Author').fill('Jane Austen');
    await page.getByRole('button', { name: 'Create book' }).click();
    await expect(page).toHaveURL(/\/books\/\d+$/);
    books.set(title, new URL(page.url()).pathname);
}

/** Lends the book `title` to `borrower` through the form. */
async function lend(page: Page, title: string, borrower: string): Promise<void> {
    await page.goto('/loans/create');
    await page.getByLabel('Borrower').fill(borrower);
    await page.getByLabel('Book').selectOption({ label: title });
    await page.getByLabel('Due at').fill('2027-01-15T09:30');
    await page.getByRole('button', { name: 'Create loan' }).click();
    await expect(page).toHaveURL(/\/loans\/\d+$/);
}

scenario('lend-books/a-books-loans', {
    starts: [
        'the user lent a book twice, and has a book never lent',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await add(page, 'Persuasion');
            await add(page, 'Sanditon');
            await lend(page, 'Persuasion', 'Grace');
            await lend(page, 'Persuasion', 'Henry');
        },
    ],
    steps: [
        [
            'open the book lent twice',
            async ({ page }) => {
                await page.goto(books.get('Persuasion') ?? '/books');
                await expect(page.getByRole('heading', { name: 'Loans' })).toBeVisible();
                await expect(loans(page).getByRole('row')).toHaveCount(3);
                await expect(loans(page).getByRole('link')).toHaveText(['Henry', 'Grace']);
                await loans(page).getByRole('link', { name: 'Grace' }).click();
                await expect(page.locator('[data-field="borrower"]')).toHaveText('Grace');
            },
        ],
        [
            'open the book never lent',
            async ({ page }) => {
                await page.goto(books.get('Sanditon') ?? '/books');
            },
        ],
    ],
    outcome: [
        'the first lists both loans, the newest first, and the other says it has none',
        async ({ page }) => {
            await expect(loans(page)).toContainText('No loans yet.');
            await expect(loans(page).getByRole('table')).toHaveCount(0);
        },
    ],
});
