// The scenario `made` of `product/capabilities/export-dashboard.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';
import { createTask } from '../pages';
import { exportMade, thisMonth } from '../shared';

let address = '';
let file = '';

scenario('export-dashboard/made', {
    starts: [
        'the user has tasks due this month',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await createTask(page, { title: 'Order salt', due: thisMonth() });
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
                await page.goto('/inbox');
                const ready = { hasText: 'Export CSV is ready' };
                const notice = page.locator('[data-slot="inbox-list"] li', ready).first();
                const downloaded = page.waitForEvent('download');
                await notice.getByRole('button', { name: 'Open' }).click();
                const download = await downloaded;
                expect(new URL(download.url()).pathname).toBe(address);
                const answer = await page.request.get(address);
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
