import { expect } from '@playwright/test';

import { scenario } from '../scenario';

/* A comment may say `unwritten`, or hold an empty `() => {}`. */
scenario('finish-task/from-the-list', {
    starts: ['/tasks', async ({ page }) => void (await page.goto('/tasks'))],
    steps: [
        ['open the task "Call home"', async ({ page }) => page.getByText('Call home // today').click()],
        ['delete it', async ({ page }) => page.getByText('Delete').click()],
    ],
    outcome: ['the task is no longer listed', ({ page }) => expect(page.getByText('Call home')).toHaveCount(0)],
});
