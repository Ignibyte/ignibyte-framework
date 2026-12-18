// The scenario `public-part` of `product/capabilities/read-notice.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { scenario } from '../scenario';

/** The notice's path, which the start finds. */
let notice = '';

scenario('read-notice/public-part', {
    starts: [
        'an admin has posted an announcement with a cost',
        async ({ page }) => {
            await signIn(page, createUser('Nora', 'admin'));
            await page.goto('/announcements/create');
            await page.getByLabel('Title').fill('The gate is mended');
            await page.getByLabel('Body').fill('Use the side door until Friday.');
            await page.getByLabel('Cost').fill('4321.09');
            await page.getByRole('button', { name: 'Create announcement' }).click();
            await expect(page).toHaveURL(/\/announcements\/\d+$/);
            notice = new URL(page.url()).pathname.replace('/announcements/', '/notices/');
            await signOut(page);
        },
    ],
    steps: [
        [
            'open its notice',
            async ({ page }) => {
                await page.goto(notice);
            },
        ],
    ],
    outcome: [
        'it shows the title and the body, and no cost',
        async ({ page }) => {
            const main = page.locator('[data-region="main"]');
            await expect(main).toContainText('The gate is mended');
            await expect(main).toContainText('Use the side door until Friday.');
            expect(await page.content()).not.toContain('4321');
        },
    ],
});
