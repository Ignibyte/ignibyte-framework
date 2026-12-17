// The scenario `add-a-task` of `product/capabilities/track-tasks.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('track-tasks/add-a-task', {
    starts: [
        '/tasks',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await page.goto('/tasks');
        },
    ],
    steps: [
        [
            'add a task with a title and a due date',
            async ({ page }) => {
                await page.getByRole('link', { name: 'New task' }).click();
                await page.getByLabel('Title').fill('Call home');
                await page.getByLabel('Due').fill('2027-02-01');
                await page.getByRole('button', { name: 'Create task' }).click();
                await expect(page).toHaveURL(/\/tasks\/\d+$/);
            },
        ],
        [
            'mark it done',
            async ({ page }) => {
                await page.getByRole('link', { name: 'Edit' }).click();
                await page.getByLabel('Done').check();
                await page.getByRole('button', { name: 'Save task' }).click();
                await expect(page).toHaveURL(/\/tasks\/\d+$/);
            },
        ],
    ],
    outcome: [
        "the task's page says it is done",
        async ({ page }) => {
            await expect(page.locator('[data-field="title"]')).toHaveText('Call home');
            await expect(page.locator('[data-field="done"]')).toHaveText('Yes');
        },
    ],
});
