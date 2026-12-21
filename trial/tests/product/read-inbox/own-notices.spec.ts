// The scenario `own-notices` of `product/capabilities/read-inbox.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, run, signIn, signOut } from '../app';
import { scenario } from '../scenario';
import { createTask } from '../pages';

const ana = createUser('Ana');
const bo = createUser('Bo');
let address = '';

/** Ana's notices, on the inbox's page. */
const notices = '[data-slot="inbox-list"]';

scenario('read-inbox/own-notices', {
    starts: [
        'Ana has a reminder in her inbox, and Bo has none',
        async ({ page }) => {
            await signIn(page, ana);
            await createTask(page, { title: `Renew the lease ${ana.email}`, due: '2026-11-02' });
            const at = '2026-11-02T08:00:00Z';
            const ran = run(['jobs:run', 'send_reminders', '--for', at]);
            expect(ran.status, ran.output).toBe(0);
            const worked = run(['queue:work', '--stop-when-empty']);
            expect(worked.status, worked.output).toBe(0);
            await page.goto('/inbox');
            const form = page.locator(`${notices} form`);
            address = (await form.getAttribute('action')) ?? '';
            expect(address).toMatch(/^\/inbox\/\d+$/);
            await signOut(page);
        },
    ],
    steps: [
        [
            "Bo opens Ana's reminder by its address",
            async ({ page }) => {
                await signIn(page, bo);
                await page.goto('/inbox');
                await expect(page.getByText('Nothing has come yet')).toBeVisible();
                const field = page.locator('input[name="_token"]').first();
                const token = await field.inputValue();
                const form = { _token: token };
                const answer = await page.request.post(address, { form });
                expect(answer.status()).toBe(404);
                await signOut(page);
            },
        ],
        [
            'Ana opens her inbox',
            async ({ page }) => {
                await signIn(page, ana);
                await page.goto('/inbox');
                const notice = page.locator(`${notices} li`);
                await expect(notice).toContainText('New');
            },
        ],
        [
            'Ana opens the reminder',
            async ({ page }) => {
                await page.getByRole('button', { name: 'Open' }).click();
                await expect(page).toHaveURL(/\/tasks$/);
            },
        ],
    ],
    outcome: [
        "Bo is refused; Ana's reminder is listed unread, and opening it reads it",
        async ({ page }) => {
            await page.goto('/inbox');
            const notice = page.locator(`${notices} li`);
            await expect(notice).toContainText('Tasks due by 2026-11-02');
            await expect(notice).not.toContainText('New');
        },
    ],
});
