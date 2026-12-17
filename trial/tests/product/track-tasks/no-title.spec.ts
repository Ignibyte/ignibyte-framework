// The scenario `no-title` of `product/capabilities/track-tasks.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

scenario('track-tasks/no-title', {
    starts: [
        '/tasks/create',
        async ({ page }) => {
            await signIn(page, createUser('Ada'));
            await page.goto('/tasks/create');
        },
    ],
    steps: [
        [
            'save the form with no title',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Create task' }).click();
            },
        ],
    ],
    outcome: [
        'the form says the title is missing, and no task is added',
        async ({ page }) => {
            await expect(page.getByLabel('Title')).toHaveAccessibleDescription('The title field is required.');
            await page.goto('/tasks');
            await expect(page.getByRole('row')).toHaveCount(0);
        },
    ],
});
