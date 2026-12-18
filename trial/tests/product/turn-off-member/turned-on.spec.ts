// The scenario `turned-on` of `product/capabilities/turn-off-member.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, person, signIn, signOut, type User } from '../app';
import { scenario } from '../scenario';
import { choosePassword, linkFor } from '../shared';

/** The member, and the password they choose when they come back. */
let flo: User;
const again = person('Flo').password;

scenario('turn-off-member/turned-on', {
    starts: [
        'a member is turned off',
        async ({ page }) => {
            flo = createUser('Flo', 'editor');
            await signIn(page, createUser('Ada', 'admin'));
            await page.goto(`/staff?search=${flo.email}`);
            await page.getByRole('link', { name: 'Flo' }).click();
            await page.getByRole('button', { name: 'Turn off' }).click();
            await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click();
        },
    ],
    steps: [
        [
            'an admin turns them on',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Turn on and invite again' }).click();
                await expect(page.getByRole('button', { name: 'Turn off' })).toBeVisible();
                await signOut(page);
            },
        ],
        [
            'they choose a password by the new link',
            async ({ page }) => {
                await choosePassword(page, linkFor(flo.email), again);
            },
        ],
    ],
    outcome: [
        'they sign in again',
        async ({ page }) => {
            await signIn(page, { ...flo, password: again });
            await expect(page.locator('[data-region="header"]').getByRole('button', { name: 'Flo' })).toBeVisible();
        },
    ],
});
