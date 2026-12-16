// The scenario `beside-the-reports` of `product/capabilities/see-what-is-left.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { scenario } from '../scenario';

/** The block on a page. */
const block = (page: Page) => page.locator('[data-slot="block-your-tasks"]');

/** Adds a task through the form. */
async function add(page: Page, title: string, status: 'todo' | 'done'): Promise<void> {
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Status').selectOption(status);
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

scenario('see-what-is-left/beside-the-reports', {
    starts: [
        'the editor has one task to do and one done',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'editor'));
            await add(page, 'Call home', 'todo');
            await add(page, 'Pay the rent', 'done');
        },
    ],
    steps: [
        [
            'open the reports',
            async ({ page }) => {
                await page.goto('/reports');
                await expect(page).toHaveTitle(/Reports/);
            },
        ],
    ],
    outcome: [
        'the task to do is beside them, and the one done is not',
        async ({ page }) => {
            await expect(page.locator('[data-region="aside"]')).toContainText('Your tasks');
            await expect(block(page).getByRole('link')).toHaveText(['Call home']);
        },
    ],
});
