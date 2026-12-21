// The scenario `off-not-offered` of `product/capabilities/turn-off-member.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';
import { shown } from '../pages';
import { announcedBy } from '../shared';

/** The editor turned off, by the name no other scenario gives. */
const name = 'Eustace';

/** The editor's announcement's address. */
let at = '';

/** The labels of the select `label` on `page`, which offers the admin, an active member. */
async function offered(page: Page, label: string): Promise<string[]> {
    const select = page.getByLabel(label, { exact: true });
    await expect(select).toBeVisible();
    const labels = await select.locator('option').allTextContents();
    expect(labels).toContain('Ada');
    return labels;
}

scenario('turn-off-member/off-not-offered', {
    starts: [
        'an editor wrote an announcement, and an admin turned the editor off',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
            const editor = createUser(name, 'editor');
            await announcedBy(page, 'The boiler is serviced', name);
            at = new URL(page.url()).pathname;
            await page.goto(`/staff?search=${encodeURIComponent(editor.email)}`);
            await page.getByRole('link', { name }).click();
            await page.getByRole('button', { name: 'Turn off' }).click();
            await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click();
            await expect(page.getByRole('button', { name: 'Turn on and invite again' })).toBeVisible();
        },
    ],
    steps: [
        [
            'the admin opens a new announcement',
            async ({ page }) => {
                await page.goto('/announcements/create');
                expect(await offered(page, 'Written by (optional)')).not.toContain(name);
            },
        ],
        [
            'the admin opens the pass-on form',
            async ({ page }) => {
                await page.goto(at);
                await page.getByRole('link', { name: 'Pass on' }).click();
                expect(await offered(page, 'To')).not.toContain(name);
            },
        ],
        [
            "the admin saves the editor's announcement",
            async ({ page }) => {
                await page.goto(`${at}/edit`);
                expect(await offered(page, 'Written by (optional)')).toContain(name);
                await page.getByRole('button', { name: 'Save announcement' }).click();
            },
        ],
    ],
    outcome: [
        'no new choice offers the editor, and the announcement keeps them as its writer',
        async ({ page }) => {
            await expect(page).toHaveURL(new RegExp(`${at}$`));
            await expect(shown(page, 'written_by_id')).toHaveText(name);
        },
    ],
});
