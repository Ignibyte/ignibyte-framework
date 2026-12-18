// The scenario `counted` of `product/capabilities/see-dashboard.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

/** The first day of the month `back` months before this one, in UTC. */
function monthsAgo(back: number): string {
    const now = new Date();
    const day = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, 1));
    return day.toISOString().slice(0, 10);
}

/** The month `back` months before this one, as a chart names it. */
function monthName(back: number): string {
    const day = new Date(`${monthsAgo(back)}T00:00:00Z`);
    return day.toLocaleString('en-US', { month: 'long', year: 'numeric', timeZone: 'UTC' });
}

scenario('see-dashboard/counted', {
    starts: [
        'the user has tasks due this month and two months back',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            for (const [title, budget, back] of [
                ['Order salt', '10', 0],
                ['Mend the gate', '100', 2],
            ] as const) {
                await page.goto('/tasks/create');
                await page.getByLabel('Title').fill(title);
                await page.getByLabel('Budget').fill(budget);
                await page.getByLabel('Due').fill(monthsAgo(back));
                await page.getByRole('button', { name: 'Create task' }).click();
                await expect(page).toHaveURL(/\/tasks\/\d+$/);
            }
        },
    ],
    steps: [
        [
            'open the dashboard',
            async ({ page }) => {
                await page.locator('[data-region="nav"]').getByRole('link', { name: 'Dashboard' }).click();
                await expect(page.getByRole('heading', { level: 1, name: 'Dashboard' })).toBeVisible();
            },
        ],
    ],
    outcome: [
        'each month of the budget has its sum, and a month with no task has none',
        async ({ page }) => {
            const budget = page.locator('section[data-panel="budget"]');
            await budget.getByText('Show as a table').click();
            const rows = budget.getByRole('table').getByRole('row');
            await expect(rows).toHaveCount(13);
            await expect(rows.filter({ hasText: monthName(0) })).toContainText('10.00');
            await expect(rows.filter({ hasText: monthName(1) })).toContainText('0.00');
            await expect(rows.filter({ hasText: monthName(2) })).toContainText('100.00');
        },
    ],
});
