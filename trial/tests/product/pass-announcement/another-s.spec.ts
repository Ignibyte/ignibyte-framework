// The scenario `another-s` of `product/capabilities/pass-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { scenario } from '../scenario';
import { shown } from '../pages';
import { announcedBy } from '../shared';

scenario('pass-announcement/another-s', {
    starts: [
        'an editor reads an announcement another editor wrote',
        async ({ page }) => {
            await signIn(page, createUser('Leopold', 'editor'));
            await announcedBy(page, 'The van is booked', 'Leopold');
            await signOut(page);
            await signIn(page, createUser('Ada', 'editor'));
        },
    ],
    steps: [
        [
            'open it',
            async ({ page }) => {
                await page.goto('/announcements');
                await page.getByRole('link', { name: 'The van is booked' }).click();
            },
        ],
    ],
    outcome: [
        'it offers no way to pass it on',
        async ({ page }) => {
            await expect(shown(page, 'title')).toHaveText('The van is booked');
            await expect(page.getByRole('link', { name: 'Pass on' })).toHaveCount(0);
        },
    ],
});
