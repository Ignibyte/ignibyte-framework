// The scenario `sign-in-and-out` of `product/capabilities/open-session.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, submitSignIn } from '../app';
import { scenario } from '../scenario';

const ada = createUser('Ada');

scenario('open-session/sign-in-and-out', {
    starts: [
        '/sign-in',
        async ({ page }) => {
            await page.goto('/sign-in');
            await expect(page.getByRole('heading', { level: 1, name: 'Sign in' })).toBeVisible();
        },
    ],
    steps: [
        [
            'sign in with the email and the password',
            async ({ page }) => {
                await submitSignIn(page, ada.email, ada.password);
                await expect(page).toHaveURL(/\/account$/);
            },
        ],
        [
            'open the account page',
            async ({ page }) => {
                await page.goto('/account');
                await expect(page.locator('[data-region="main"]')).toContainText(ada.email);
            },
        ],
        [
            'sign out',
            async ({ page }) => {
                await page.getByRole('button', { name: ada.name }).click();
                await page.getByRole('menuitem', { name: 'Sign out' }).click();
                await expect(page).toHaveURL(/\/sign-in$/);
            },
        ],
    ],
    outcome: [
        'the account page asks for a sign-in again',
        async ({ page }) => {
            await page.goto('/account');
            await expect(page).toHaveURL(/\/sign-in$/);
        },
    ],
});
