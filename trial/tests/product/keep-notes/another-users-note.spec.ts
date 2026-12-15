// The scenario `another-users-note` of `product/capabilities/keep-notes.toml`. This file is the app's: it was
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
let status: number | undefined;

scenario('keep-notes/another-users-note', {
    starts: [
        'another user has a note',
        async ({ browser }) => {
            const context = await browser.newContext();
            const theirs = await context.newPage();
            await signIn(theirs, createUser('Ben'));
            note = await write(theirs, 'Private');
            await context.close();
        },
    ],
    steps: [
        [
            'open the note by its address',
            async ({ page }) => {
                await signIn(page, createUser('Ada'));
                expectAnswer(note, 404);
                status = (await page.goto(note))?.status();
            },
        ],
    ],
    outcome: [
        'the app answers that there is no such page',
        async ({ page }) => {
            expect(status).toBe(404);
            await expect(page.locator('[data-region="main"]')).not.toContainText('Private');
        },
    ],
});
