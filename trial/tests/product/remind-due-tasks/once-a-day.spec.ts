// The scenario `once-a-day` of `product/capabilities/remind-due-tasks.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, run, signIn, type Ran } from '../app';
import { scenario } from '../scenario';
import { createTask } from '../pages';

const ana = createUser('Ana');
const soon = `Call the plumber ${ana.email}`;
const later = `Paint the shed ${ana.email}`;
let again = '';
let mailed = '';

/** Runs the reminders for the moment `at`, as `jobs:run` does by hand. */
function remind(at: string): Ran {
    return run(['jobs:run', 'send_reminders', '--for', at]);
}

scenario('remind-due-tasks/once-a-day', {
    starts: [
        'Ana has a task due on the first of December, and one due after it',
        async ({ page }) => {
            await signIn(page, ana);
            await createTask(page, { title: soon, due: '2026-12-01' });
            await createTask(page, { title: later, due: '2026-12-05' });
        },
    ],
    steps: [
        [
            'run the reminders for the first of December',
            async () => {
                const ran = remind('2026-12-01T09:15:00Z');
                expect(ran.status, ran.output).toBe(0);
                const queued = 'Queued `send_reminders` for 2026-12-01T07:00:00Z.';
                expect(ran.output).toContain(queued);
                await Promise.resolve();
            },
        ],
        [
            'run them again for that day',
            async () => {
                const ran = remind('2026-12-01T23:59:00Z');
                expect(ran.status, ran.output).toBe(0);
                again = ran.output;
                await Promise.resolve();
            },
        ],
        [
            'work the queue',
            async () => {
                const ran = run(['queue:work', '--stop-when-empty']);
                expect(ran.status, ran.output).toBe(0);
                mailed = ran.output;
                await Promise.resolve();
            },
        ],
    ],
    outcome: [
        'Ana has one notice and one mail, of the task due by then; the second run queued nothing',
        async ({ page }) => {
            const said = 'was queued for 2026-12-01T07:00:00Z already';
            expect(again).toContain(said);
            await page.goto('/inbox');
            const notices = page.locator('[data-slot="inbox-list"] li');
            await expect(notices).toHaveCount(1);
            await expect(notices).toContainText('Tasks due by 2026-12-01');
            await expect(notices).toContainText(soon);
            await expect(notices).not.toContainText(later);
            expect(mailed).toContain('These tasks are due by 2026-12-01 and not yet done:');
            expect(mailed).toContain(soon);
            expect(mailed).not.toContain(later);
        },
    ],
});
