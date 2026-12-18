// The scenario `link-used-once` of `product/capabilities/add-member.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, person, signIn, signOut } from '../app';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';
import { choosePassword, invite, linkFor } from '../shared';

/** Who is invited. */
const hal = person('Hal');

/** The link they were mailed. */
let link = '';

scenario('add-member/link-used-once', {
    starts: [
        'a person was invited, and chose a password by their link',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
            await invite(page, hal, 'Editor');
            await signOut(page);
            link = linkFor(hal.email);
            await choosePassword(page, link, hal.password);
        },
    ],
    steps: [
        [
            'open the link again',
            async ({ page }) => {
                expectAnswer(link, 403);
                await page.goto(link);
            },
        ],
    ],
    outcome: [
        'it is refused, and says why',
        async ({ page }) => {
            await expect(page.getByText('This link was used or is out of date.')).toBeVisible();
            await expect(page.getByLabel('Password', { exact: true })).toHaveCount(0);
        },
    ],
});
