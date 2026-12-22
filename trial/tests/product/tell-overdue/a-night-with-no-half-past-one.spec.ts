// The scenario `a-night-with-no-half-past-one` of `product/capabilities/tell-overdue.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, run, signIn } from '../app';
import { createTask } from '../pages';
import { scenario } from '../scenario';

const ana = createUser('Ana');
const title = `Return the ladder ${ana.email}`;
let said: string[] = [];

/** Runs the job for the moment `at`, as `jobs:run` does by hand, and gives what it said. */
function tell(at: string): string {
    const ran = run(['jobs:run', 'tell_overdue', '--for', at]);
    expect(ran.status, ran.output).toBe(0);
    return ran.output;
}

scenario('tell-overdue/a-night-with-no-half-past-one', {
    starts: [
        'Ana has a task due on the day before the clocks go forward in London',
        async ({ page }) => {
            await signIn(page, ana);
            await createTask(page, { title, due: '2021-03-27' });
        },
    ],
    steps: [
        [
            'run the job for the night before, for that night and for the one after',
            async () => {
                const noons = ['2021-03-27T12:00:00Z', '2021-03-28T12:00:00Z', '2021-03-29T12:00:00Z'];
                said = noons.map(tell);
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
        'each night has its own moment, and Ana is told on the two nights after the task was due',
        async ({ page }) => {
            const [before, forward, after] = said;
            expect(before).toContain('Queued `tell_overdue` for 2021-03-27T01:30:00Z.');
            // 02:30 in London, as 01:30 was skipped.
            expect(forward).toContain('Queued `tell_overdue` for 2021-03-28T01:30:00Z.');
            expect(after).toContain('Queued `tell_overdue` for 2021-03-29T00:30:00Z.');
            await page.goto('/inbox');
            const notices = page.locator('[data-slot="inbox-list"] li');
            await expect(notices).toHaveCount(2);
            await expect(notices.filter({ hasText: 'Tasks due by 2021-03-27' })).toHaveCount(1);
            await expect(notices.filter({ hasText: 'Tasks due by 2021-03-28' })).toHaveCount(1);
        },
    ],
});
