// The scenario `changed-underneath` of `product/capabilities/keep-notes.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';

/** Writes a note through the form, and returns its page's path. */
async function write(page: Page, title: string): Promise<string> {
    await page.goto('/notes/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Body').fill('Eggs and bread');
    await page.getByRole('button', { name: 'Create note' }).click();
    await expect(page).toHaveURL(/\/notes\/\d+$/);
    return new URL(page.url()).pathname;
}

let note = '';
let second: Page;

scenario('keep-notes/changed-underneath', {
    starts: [
        'the edit form of a note is open in two tabs',
        async ({ page, context }) => {
            await signIn(page, createUser('Ada'));
            note = await write(page, 'Draft');
            second = await context.newPage();
            await page.goto(`${note}/edit`);
            await second.goto(`${note}/edit`);
        },
    ],
    steps: [
        [
            'save a change in the first tab',
            async ({ page }) => {
                await page.getByLabel('Title').fill('Saved first');
                await page.getByRole('button', { name: 'Save note' }).click();
                await expect(page).toHaveURL(new RegExp(`${note}$`));
            },
        ],
        [
            'save another in the second',
            async () => {
                await second.getByLabel('Title').fill('Saved second');
                expectAnswer(`${note}/edit`, 409);
                await second.getByRole('button', { name: 'Save note' }).click();
            },
        ],
    ],
    outcome: [
        'the second is refused, and the note has the first change',
        async ({ page }) => {
            await expect(second.getByText('This was changed after you opened the form')).toBeVisible();
            await page.reload();
            await expect(page.locator('[data-field="title"]')).toHaveText('Saved first');
        },
    ],
});
