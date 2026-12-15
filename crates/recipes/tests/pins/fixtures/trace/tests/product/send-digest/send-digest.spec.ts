import { expect } from '@playwright/test';

import { run } from '../app';
import { scenario } from '../scenario';

scenario('send-digest/send-digest', {
    starts: ['a user has an open task', async ({ page }) => void (await page.goto('/tasks'))],
    steps: [['run digests:send', async () => void run(['digests:send'])]],
    outcome: ['the user has a mail naming the task', async () => expect(run(['queue:work']).output).toContain('Call')],
});
