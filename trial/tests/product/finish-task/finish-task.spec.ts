// The scenario `finish-task` of `product/capabilities/finish-task.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';
import { finishTask, shown } from '../pages';
import { taskToDo } from '../shared';

/** How it went, as its form is filled. */
const how = { how: 'The depot had none.', minutes: '25' };

scenario('finish-task/finish-task', {
    starts: ['a user has a task to do', async ({ page }) => taskToDo(page)],
    steps: [['finish it, saying how it went', async ({ page }) => finishTask(page, page.url(), how)]],
    outcome: [
        'the task is done, and a note says how it went',
        async ({ page }) => {
            await expect(shown(page, 'status')).toHaveText('Done');
            await page.goto('/notes');
            await page.getByRole('link', { name: 'Done: Order salt' }).click();
            await expect(shown(page, 'body')).toHaveText('The depot had none.');
        },
    ],
});
