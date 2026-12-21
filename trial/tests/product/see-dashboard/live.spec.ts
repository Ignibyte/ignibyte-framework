// The scenario `live` of `product/capabilities/see-dashboard.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';
import { createTask } from '../pages';

/** Bo's dashboard, open beside Ada's. */
let bo: Page | undefined;

/** The open count of the dashboard on `page`. */
const open = (page: Page) => page.locator('section[data-panel="open"] p').first();

/** Opens the dashboard on `page` and marks the window, which a reload would lose. */
async function watch(page: Page): Promise<void> {
    await page.goto('/dashboard');
    await expect(open(page)).toHaveText('0');
    await page.evaluate(() => Object.assign(window, { kept: true }));
}

scenario('see-dashboard/live', {
    starts: [
        'Ada and Bo each have the dashboard open',
        async ({ page, browser }) => {
            await signIn(page, createUser('Ada'));
            await watch(page);
            bo = await (await browser.newContext()).newPage();
            await signIn(bo, createUser('Bo'));
            await watch(bo);
        },
    ],
    steps: [
        [
            'Ada adds a task in another tab',
            async ({ context }) => {
                const tab = await context.newPage();
                await createTask(tab, { title: 'Count me', due: '2026-12-31' });
                await tab.close();
            },
        ],
    ],
    outcome: [
        "Ada's open count is one more with no reload, and Bo's is as it was",
        async ({ page }) => {
            await expect(open(page)).toHaveText('1');
            expect(await page.evaluate(() => 'kept' in window)).toBe(true);
            if (!bo) {
                throw new Error('Bo has no dashboard open');
            }
            await expect(open(bo)).toHaveText('0');
            expect(await bo.evaluate(() => 'kept' in window)).toBe(true);
        },
    ],
});
