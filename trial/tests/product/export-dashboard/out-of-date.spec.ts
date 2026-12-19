// The scenario `out-of-date` of `product/capabilities/export-dashboard.toml`. This file is the app's:
// it was written once.

import { expect } from '@playwright/test';

import { createUser, run, signIn } from '../app';
import { scenario } from '../scenario';
import { exportMade } from '../shared';

let address = '';

scenario('export-dashboard/out-of-date', {
    starts: [
        'Ada made an export of her dashboard',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            address = await exportMade(page);
            expect((await page.request.get(address)).status()).toBe(200);
        },
    ],
    steps: [
        [
            'the exports out of date in eight days are deleted',
            async () => {
                const later = new Date(Date.now() + 8 * 24 * 3600 * 1000).toISOString();
                const ran = run(['exports:prune', '--at', `${later.slice(0, 19)}Z`]);
                expect(ran.status, ran.output).toBe(0);
            },
        ],
    ],
    outcome: [
        'her link to it is not found any more',
        async ({ page }) => {
            expect((await page.request.get(address)).status()).toBe(404);
        },
    ],
});
