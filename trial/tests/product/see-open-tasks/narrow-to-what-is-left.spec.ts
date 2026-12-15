// The scenario `narrow-to-what-is-left` of `product/capabilities/see-open-tasks.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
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

scenario('see-open-tasks/narrow-to-what-is-left', {
    starts: [
        'the user has one task to do and one done',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await add(page, 'Call home', false);
            await add(page, 'Pay the rent', true);
        },
    ],
    steps: [
        [
            'open the list of tasks',
            async ({ page }) => {
                await page.getByRole('link', { name: 'Open tasks' }).click();
                await expect(page.locator('tbody tr')).toHaveCount(2);
            },
        ],
        [
            'choose the status to do',
            async ({ page }) => {
                await page.getByLabel('Status').selectOption('todo');
                await page.getByRole('button', { name: 'Search' }).click();
                await expect(page).toHaveURL(/status=todo/);
            },
        ],
    ],
    outcome: [
        'it has the task to do alone',
        async ({ page }) => {
            await expect(page.locator('tbody tr td:first-child')).toHaveText(['Call home']);
        },
    ],
});
