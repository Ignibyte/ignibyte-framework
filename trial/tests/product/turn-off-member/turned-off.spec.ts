// The scenario `turned-off` of `product/capabilities/turn-off-member.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn, submitSignIn, type User } from '../app';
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

scenario('turn-off-member/turned-off', {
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
            'the admin turns the editor off',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Turn off' }).click();
                await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click();
                await expect(page.getByRole('button', { name: 'Turn on and invite again' })).toBeVisible();
            },
        ],
    ],
    outcome: [
        "the editor's next page sends them to sign in, and their password no longer lets them in",
        async () => {
            const page = theEditors();
            await page.goto('/tasks');
            await expect(page).toHaveURL(/\/sign-in$/);
            await submitSignIn(page, ed.email, ed.password);
            await expect(page).toHaveURL(/\/sign-in$/);
        },
    ],
});
