// The scenario `no-new-one` of `product/capabilities/answer-inquiries.toml`. This file is the app's: it was
// written once. The names are the model's.

import { expect } from '@playwright/test';

import { createUser, signIn } from '../app';
import { expectAnswer } from '../guard';
import { shown } from '../pages';
import { scenario } from '../scenario';
import { askAbout, noticeRead } from '../shared';

/** Who asks, whom the admin finds by it. */
const visitor = `ida-${Date.now()}@example.test`;

scenario('answer-inquiries/no-new-one', {
    starts: [
        'a visitor has asked about a notice',
        async ({ page }) => {
            await noticeRead(page, 'The yard is shut');
            await askAbout(page, 'Ida', visitor);
            await expect(page.locator('[data-messages]')).toContainText('Thank you');
        },
    ],
    steps: [
        [
            'open the inquiries as an admin',
            async ({ page }) => {
                await signIn(page, createUser('Ada', 'admin'));
                await page.goto('/inquiries');
                await expect(page.getByRole('heading', { level: 1, name: 'Inquiries' })).toBeVisible();
            },
        ],
        [
            "open the visitor's inquiry",
            async ({ page }) => {
                await page.getByRole('row').filter({ hasText: visitor }).getByRole('link').first().click();
                await expect(page).toHaveURL(/\/inquiries\/\d+$/);
            },
        ],
    ],
    outcome: [
        'it shows the question, and no form adds an inquiry',
        async ({ page }) => {
            await expect(shown(page, 'question')).toHaveText('Is the yard open on Sunday?');
            await page.goto('/inquiries');
            await expect(page.getByRole('link', { name: /New inquiry/ })).toHaveCount(0);
            expectAnswer('/inquiries/create', 404);
            const answer = await page.goto('/inquiries/create');
            expect(answer?.status()).toBe(404);
        },
    ],
});
