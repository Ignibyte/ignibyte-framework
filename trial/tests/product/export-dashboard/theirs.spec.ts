// The scenario `theirs` of `product/capabilities/export-dashboard.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { scenario } from '../scenario';
import { exportMade } from '../shared';

let address = '';
let status = 0;
let body = '';

scenario('export-dashboard/theirs', {
    starts: [
        'Ada made an export of her dashboard',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            address = await exportMade(page);
            await signOut(page);
        },
    ],
    steps: [
        [
            'Bo opens its address',
            async ({ page }) => {
                await signIn(page, createUser('Bo'));
                const answer = await page.request.get(address);
                status = answer.status();
                body = await answer.text();
            },
        ],
    ],
    outcome: [
        'Bo is told there is no such page, and sees none of it',
        async () => {
            expect(status).toBe(404);
            expect(body).not.toContain('"Panel","Group","Value"');
        },
    ],
});
