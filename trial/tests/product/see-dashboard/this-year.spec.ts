// The scenario `this-year` of `product/capabilities/see-dashboard.toml`. This file is the app's: it was
// written once. The names are the model's.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { createTask, openDashboard } from '../pages';
import { scenario } from '../scenario';

/** The fifteenth of the month `back` months before this one, in UTC. */
function monthsAgo(back: number): string {
    const now = new Date();
    const day = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, 15));
    return day.toISOString().slice(0, 10);
}

scenario('see-dashboard/this-year', {
    starts: [
        'the user has a task due last month and one due over a year back',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await createTask(page, { title: 'Mend the gate', due: monthsAgo(1) });
            await createTask(page, { title: 'Paint the shed', due: monthsAgo(13) });
        },
    ],
    steps: [['open the dashboard', async ({ page }) => openDashboard(page)]],
    outcome: [
        'the panel of the last twelve months counts the one due last month alone',
        async ({ page }) => {
            const panel = page.locator('section[data-panel="due_in_year"]');
            await expect(panel).toContainText('Todo has the most, 1 of 1.');
            const todo = panel.getByRole('table').getByRole('row').filter({ hasText: 'Todo' });
            await expect(todo.getByRole('cell')).toHaveText('1');
        },
    ],
});
