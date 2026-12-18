// The scenario `made-an-admin` of `product/capabilities/change-member-role.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn, type User } from '../app';
import { scenario } from '../scenario';

/** The editor, and their own browser. */
let ed: User;
let edsPage: Page | undefined;

/** The editor's page, which the start opened. */
function theEditors(): Page {
    if (!edsPage) {
        throw new Error('the editor has no page open');
    }
    return edsPage;
}

scenario('change-member-role/made-an-admin', {
    starts: [
        'an editor is signed in, and an admin on their page',
        async ({ page, browser }) => {
            ed = createUser('Ed', 'editor');
            edsPage = await (await browser.newContext()).newPage();
            await signIn(edsPage, ed);
            await signIn(page, createUser('Ada', 'admin'));
            await page.goto(`/staff?search=${ed.email}`);
            await page.getByRole('link', { name: 'Ed' }).click();
            await expect(page.locator('[data-view="staff/member"]')).toBeVisible();
        },
    ],
    steps: [
        [
            'the admin makes the editor an admin',
            async ({ page }) => {
                await page.getByLabel('Role').selectOption({ label: 'Admin' });
                await page.getByRole('button', { name: 'Change the role' }).click();
                await expect(page.locator('[data-field="role"]')).toHaveText('Admin');
            },
        ],
    ],
    outcome: [
        'the editor may open the staff page',
        async () => {
            const page = theEditors();
            await page.goto('/staff');
            await expect(page.getByRole('heading', { name: 'Staff' })).toBeVisible();
        },
    ],
});
