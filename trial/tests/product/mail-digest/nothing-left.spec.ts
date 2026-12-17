// The scenario `nothing-left` of `product/capabilities/mail-digest.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, run, signIn } from '../app';
import { scenario } from '../scenario';

/** Adds a task through the form. */
async function add(page: Page, title: string, done: boolean): Promise<void> {
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Done').setChecked(done);
    await page.getByLabel('Status').selectOption(done ? 'done' : 'todo');
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

const ada = createUser('Ada');
const title = `Call home ${ada.email}`;
let sent = '';

scenario('mail-digest/nothing-left', {
    starts: [
        "a user's only task is done",
        async ({ page }) => {
            await signIn(page, ada);
            await add(page, title, true);
        },
    ],
    steps: [
        [
            'run digests:send',
            async () => {
                const ran = run(['digests:send']);
                expect(ran.status, ran.output).toBe(0);
                await Promise.resolve();
            },
        ],
        [
            "let the queue's worker run",
            async () => {
                const ran = run(['queue:work', '--stop-when-empty']);
                expect(ran.status, ran.output).toBe(0);
                sent = ran.output;
                await Promise.resolve();
            },
        ],
    ],
    outcome: [
        'the user has no mail',
        async () => {
            expect(sent).not.toContain(ada.email);
            await Promise.resolve();
        },
    ],
});
