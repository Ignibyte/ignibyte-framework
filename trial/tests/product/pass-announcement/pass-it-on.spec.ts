// The scenario `pass-it-on` of `product/capabilities/pass-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';
import { shown } from '../pages';
import { announcedBy } from '../shared';

scenario('pass-announcement/pass-it-on', {
    starts: [
        'an editor has written an announcement, and an admin is on the team',
        async ({ page }) => {
            createUser('Ottoline', 'admin');
            await signIn(page, createUser('Perpetua', 'editor'));
            await announcedBy(page, 'The gate sticks', 'Perpetua');
        },
    ],
    steps: [
        [
            'pass it on to the admin',
            async ({ page }) => {
                await page.getByRole('link', { name: 'Pass on' }).click();
                await page.getByLabel('To', { exact: true }).selectOption({ label: 'Ottoline' });
                await page.getByRole('button', { name: 'Pass on' }).click();
            },
        ],
    ],
    outcome: [
        'the admin is named as its writer, and the page says it was passed on',
        async ({ page }) => {
            await expect(page.getByRole('status')).toContainText('Passed on.');
            await expect(shown(page, 'written_by_id')).toHaveText('Ottoline');
        },
    ],
});
