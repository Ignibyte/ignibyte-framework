// The scenario `once-when-the-hour-comes-twice` of `product/capabilities/tell-overdue.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, run, signIn } from '../app';
import { createTask } from '../pages';
import { scenario } from '../scenario';

const ana = createUser('Ana');
const title = `Return the ladder ${ana.email}`;
let first = '';
let second = '';

/** Runs the job for the moment `at`, as `jobs:run` does by hand, and gives what it said. */
function tell(at: string): string {
    const ran = run(['jobs:run', 'tell_overdue', '--for', at]);
    expect(ran.status, ran.output).toBe(0);
    return ran.output;
}

scenario('tell-overdue/once-when-the-hour-comes-twice', {
    starts: [
        'Ana has a task due on the day before the clocks go back in London',
        async ({ page }) => {
            await signIn(page, ana);
            await createTask(page, { title, due: '2021-10-30' });
        },
    ],
    steps: [
        [
            'run the job at the first half past one',
            async () => {
                // 01:45 in London, in summer time.
                first = tell('2021-10-31T00:45:00Z');
                await Promise.resolve();
            },
        ],
        [
            'run it again at the second',
            async () => {
                // 01:45 there again, an hour later, in winter time.
                second = tell('2021-10-31T01:45:00Z');
                await Promise.resolve();
            },
        ],
        [
            'work the queue',
            async () => {
                const ran = run(['queue:work', '--stop-when-empty']);
                expect(ran.status, ran.output).toBe(0);
                await Promise.resolve();
            },
        ],
    ],
    outcome: [
        'Ana has one notice, for the first half past one; the second run queued nothing',
        async ({ page }) => {
            expect(first).toContain('Queued `tell_overdue` for 2021-10-31T00:30:00Z.');
            expect(second).toContain('was queued for 2021-10-31T00:30:00Z already');
            await page.goto('/inbox');
            const notices = page.locator('[data-slot="inbox-list"] li');
            await expect(notices).toHaveCount(1);
            await expect(notices).toContainText('Tasks due by 2021-10-30');
            await expect(notices).toContainText(title);
        },
    ],
});
