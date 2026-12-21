// The scenario `no-time` of `product/capabilities/finish-task.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';
import { shown } from '../pages';
import { finish, taskToDo } from '../shared';

scenario('finish-task/no-time', {
    starts: ['a user has a task to do', async ({ page }) => taskToDo(page)],
    steps: [['finish it in less time than none', async ({ page }) => finish(page, '-5')]],
    outcome: [
        'the form says why, and neither the note nor the task is written',
        async ({ page }) => {
            await expect(page.locator('#field-minutes-error')).toContainText('It took some time.');
            await page.goto('/notes');
            await expect(page.getByText('Done: Order salt')).toHaveCount(0);
            await page.goto('/tasks');
            await page.getByRole('link', { name: 'Order salt' }).click();
            await expect(shown(page, 'status')).toHaveText('Todo');
        },
    ],
});
