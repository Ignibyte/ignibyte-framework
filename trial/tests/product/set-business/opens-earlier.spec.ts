// The scenario `opens-earlier` of `product/capabilities/set-business.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { field, fill, shown } from '../pages';
import { scenario } from '../scenario';

scenario('set-business/opens-earlier', {
    starts: [
        "an admin on the settings' form",
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
            await page.goto('/settings/edit');
        },
    ],
    steps: [
        [
            'have the desk open at a quarter to eight',
            async ({ page }) => {
                await fill(page, { desk_opens: '07:45' });
                await page.getByRole('button', { name: 'Save settings' }).click();
                await expect(page).toHaveURL(/\/settings$/);
            },
        ],
    ],
    outcome: [
        'the settings say 07:45, and so does the form when it is opened again',
        async ({ page }) => {
            await expect(shown(page, 'desk_opens')).toHaveText('07:45');
            await page.goto('/settings/edit');
            await expect(field(page, 'desk_opens')).toHaveValue('07:45');
        },
    ],
});
