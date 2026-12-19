// The scenario `made` of `product/capabilities/export-dashboard.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';
import { addDueTask, exportMade, thisMonth } from '../shared';

let address = '';
let file = '';

scenario('export-dashboard/made', {
    starts: [
        'the user has tasks due this month',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await addDueTask(page, 'Order salt', thisMonth());
        },
    ],
    steps: [
        [
            'export the dashboard as a CSV',
            async ({ page }) => {
                address = await exportMade(page);
            },
        ],
        [
            'open what the inbox says is ready',
            async ({ page }) => {
                const answer = await page.request.get(address);
                expect(answer.status()).toBe(200);
                expect(answer.headers()['content-disposition']).toContain('attachment');
                expect(answer.headers()['content-type']).toContain('text/csv');
                file = await answer.text();
            },
        ],
    ],
    outcome: [
        "the file holds each panel's numbers, as the dashboard shows them",
        async () => {
            expect(file.startsWith('"Panel","Group","Value"\r\n')).toBe(true);
            expect(file).toContain('"Open","","1"');
            expect(file).toContain('"By status","Todo","1"');
        },
    ],
});
