// The scenario `find-a-book` of `product/capabilities/lend-books.toml`. This file is the app's: it was
// written once. The names are the model's.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { createBook, field, fieldError, fill } from '../pages';
import { scenario } from '../scenario';

scenario('lend-books/find-a-book', {
    starts: [
        'the user has two books, and another user one called much the same',
        async ({ page }) => {
            await signIn(page, createUser('Bea'));
            await createBook(page, { title: 'Persuasion, large print', author: 'Jane Austen' });
            await signOut(page);
            await signIn(page, createUser('Ada'));
            await createBook(page, { title: 'Persuasion', author: 'Jane Austen' });
            await createBook(page, { title: 'Emma', author: 'Jane Austen' });
        },
    ],
    steps: [
        [
            'type part of a title where a loan asks for its book',
            async ({ page }) => {
                await page.goto('/loans/create');
                await field(page, 'book_id').pressSequentially('Pers');
            },
        ],
        [
            'send a title no book has',
            async ({ page }) => {
                const offered = page.locator('#field-book_id-found option');
                await expect(offered).toHaveCount(1);
                await expect(offered).toHaveAttribute('value', /^Persuasion #\d+$/);
                await fill(page, { borrower: 'Grace', book_id: 'Middlemarch' });
                await fill(page, { due_at: '2027-01-15T09:30' });
                await page.getByRole('button', { name: 'Create loan', exact: true }).click();
            },
        ],
    ],
    outcome: [
        "their own book is offered and not the other's, and the unknown title is refused",
        async ({ page }) => {
            await expect(fieldError(page, 'book_id')).toHaveText('No book is called that: pick one of those offered.');
            await expect(field(page, 'book_id')).toHaveValue('Middlemarch');
        },
    ],
});
