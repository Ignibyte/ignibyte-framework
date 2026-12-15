// The scenario `wrong-password` of `product/capabilities/open-session.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, submitSignIn } from '../app';
import { scenario } from '../scenario';

const ada = createUser('Ada');

scenario('open-session/wrong-password', {
    starts: [
        '/sign-in',
        async ({ page }) => {
            await page.goto('/sign-in');
        },
    ],
    steps: [
        [
            'sign in with a wrong password',
            async ({ page }) => {
                await submitSignIn(page, ada.email, `${ada.password}-wrong`);
            },
        ],
    ],
    outcome: [
        'the form says the credentials match no account, and no session starts',
        async ({ page }) => {
            await expect(page.getByLabel('Email')).toHaveAccessibleDescription(/credentials do not match/);
            await page.goto('/account');
            await expect(page).toHaveURL(/\/sign-in$/);
        },
    ],
});
