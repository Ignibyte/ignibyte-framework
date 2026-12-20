// The scenario `last-century` of `product/capabilities/track-tasks.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('track-tasks/last-century', {
    starts: [
        '/tasks/create',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await page.goto('/tasks/create');
        },
    ],
    steps: [
        [
            'save a task due in 1927',
            async ({ page }) => {
                await page.getByLabel('Title').fill('Wind the clock');
                await page.getByLabel('Due').fill('1927-03-01');
                await page.getByRole('button', { name: 'Create task' }).click();
            },
        ],
    ],
    outcome: [
        'the form says the due date is too early, and no task is added',
        async ({ page }) => {
            await expect(page.getByLabel('Due')).toHaveAccessibleDescription(
                'The due is in 1927; a task is due in 2000 or later.',
            );
            await page.goto('/tasks');
            await expect(page.getByRole('row')).toHaveCount(0);
        },
    ],
});
