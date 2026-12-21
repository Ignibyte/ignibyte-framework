// The scenario `an-old-one` of `product/capabilities/remove-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { createAnnouncement, deleteAnnouncement } from '../pages';
import { scenario } from '../scenario';

scenario('remove-announcement/an-old-one', {
    starts: [
        'an editor has posted an announcement',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'editor'));
            await createAnnouncement(page, { title: 'Out of date' });
            await expect(page.getByRole('button', { name: 'Delete' })).toHaveCount(0);
            await signOut(page);
        },
    ],
    steps: [
        [
            'open it as an admin and delete it',
            async ({ page }) => {
                await signIn(page, createUser('Grace', 'admin'));
                await page.goto('/announcements');
                await page.getByRole('link', { name: 'Out of date' }).click();
                await expect(page).toHaveURL(/\/announcements\/\d+$/);
                await deleteAnnouncement(page, page.url());
            },
        ],
    ],
    outcome: [
        'the list no longer has it',
        async ({ page }) => {
            await expect(page).toHaveURL(/\/announcements$/);
            await expect(page.getByRole('link', { name: 'Out of date' })).toHaveCount(0);
        },
    ],
});
