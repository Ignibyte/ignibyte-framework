// The scenario `role-changed` of `product/capabilities/assign-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn, type User } from '../app';
import { field, fieldError, shown } from '../pages';
import { scenario } from '../scenario';
import { announcedBy, assigning, memberPage } from '../shared';

/** The editor the form offers. */
let editor: User;

/** The announcement's address. */
let at = '';

scenario('assign-announcement/role-changed', {
    starts: [
        'an admin has the form open, which offers an editor',
        async ({ page }) => {
            editor = createUser('Philippa', 'editor');
            await signIn(page, createUser('Bartholomew', 'admin'));
            await announcedBy(page, 'The scales are checked', 'Bartholomew');
            at = page.url();
            await assigning(page);
            await field(page, 'to_id').selectOption({ label: 'Philippa' });
        },
    ],
    steps: [
        [
            'the editor is made an admin meanwhile',
            async ({ context }) => {
                const staff = await context.newPage();
                await memberPage(staff, editor);
                await staff.getByLabel('Role').selectOption({ label: 'Admin' });
                await staff.getByRole('button', { name: 'Change the role' }).click();
                await expect(shown(staff, 'role')).toHaveText('Admin');
                await staff.close();
            },
        ],
        [
            'give it to them',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Assign' }).click();
            },
        ],
    ],
    outcome: [
        'it is refused at the field, as they are no editor, and the writer is as it was',
        async ({ page }) => {
            await expect(fieldError(page, 'to_id')).toContainText('They are not an editor.');
            await page.goto(at);
            await expect(shown(page, 'written_by_id')).toHaveText('Bartholomew');
        },
    ],
});
