// The scenario `titled` of `product/capabilities/read-notice.toml`. This file is the app's: it was
// written once. The names are the model's.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { expectAnswer } from '../guard';
import { createAnnouncement } from '../pages';
import { scenario } from '../scenario';

/** The notice's path, which the start finds. */
let notice = '';

/** A notice no announcement has. */
const missing = '/notices/999999';

scenario('read-notice/titled', {
    starts: [
        'an admin has posted an announcement',
        async ({ page }) => {
            await signIn(page, createUser('Nora', 'admin'));
            const address = await createAnnouncement(page, { title: 'The well is dry' });
            notice = new URL(address).pathname.replace('/announcements/', '/notices/');
            await signOut(page);
        },
    ],
    steps: [
        [
            'open its notice',
            async ({ page }) => {
                await page.goto(notice);
                await expect(page.getByRole('heading', { level: 1 })).toHaveText('The well is dry');
                await expect(page).toHaveTitle(/The well is dry/);
            },
        ],
        [
            'open a notice that is not there',
            async ({ page }) => {
                expectAnswer(missing, 404);
                await page.goto(missing);
            },
        ],
    ],
    outcome: [
        'the notice is titled by the announcement, and the missing one leads home to the loan',
        async ({ page }) => {
            await expect(page.getByRole('heading', { level: 1 })).toHaveText('404');
            const main = page.locator('[data-region="main"]');
            await expect(main.getByRole('link', { name: 'Home' })).toHaveAttribute('href', '/loan');
            const header = page.locator('[data-region="header"]');
            await expect(header.locator('a').first()).toHaveAttribute('href', '/loan');
        },
    ],
});
