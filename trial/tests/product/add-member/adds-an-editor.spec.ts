// The scenario `adds-an-editor` of `product/capabilities/add-member.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, person, signIn, signOut } from '../app';
import { scenario } from '../scenario';
import { choosePassword, invite, linkFor } from '../shared';

/** Who is added. */
const grace = person('Grace');

scenario('add-member/adds-an-editor', {
    starts: [
        'an admin is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
        },
    ],
    steps: [
        [
            'invite a person as an editor',
            async ({ page }) => {
                await invite(page, grace, 'Editor');
                await signOut(page);
            },
        ],
        [
            'they choose a password by the link they are mailed',
            async ({ page }) => {
                await choosePassword(page, linkFor(grace.email), grace.password);
            },
        ],
    ],
    outcome: [
        'they sign in, and may do what an editor may',
        async ({ page }) => {
            await signIn(page, grace);
            await page.goto('/handover');
            await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
        },
    ],
});
