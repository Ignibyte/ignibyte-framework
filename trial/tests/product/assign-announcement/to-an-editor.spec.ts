// The scenario `to-an-editor` of `product/capabilities/assign-announcement.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { field, shown } from '../pages';
import { scenario } from '../scenario';
import { announcedBy, assigning, turnOff } from '../shared';

scenario('assign-announcement/to-an-editor', {
    starts: [
        'an admin reads an announcement, and one editor of the team is turned off',
        async ({ page }) => {
            createUser('Rosamund', 'editor');
            createUser('Nobody');
            await signIn(page, createUser('Bartholomew', 'admin'));
            await turnOff(page, createUser('Cordelia', 'editor'));
            await announcedBy(page, 'The scales are checked', 'Bartholomew');
        },
    ],
    steps: [
        [
            'open the form that gives it to an editor',
            async ({ page }) => {
                await assigning(page);
                const labels = await field(page, 'to_id').locator('option').allTextContents();
                expect(labels).toContain('Rosamund');
                for (const name of ['Bartholomew', 'Cordelia', 'Nobody']) {
                    expect(labels).not.toContain(name);
                }
            },
        ],
        [
            'give it to the editor it offers',
            async ({ page }) => {
                await field(page, 'to_id').selectOption({ label: 'Rosamund' });
                await page.getByRole('button', { name: 'Assign' }).click();
            },
        ],
    ],
    outcome: [
        'only the active editor was offered, and is named as its writer',
        async ({ page }) => {
            await expect(page.getByRole('status')).toContainText('Given to an editor.');
            await expect(shown(page, 'written_by_id')).toHaveText('Rosamund');
        },
    ],
});
