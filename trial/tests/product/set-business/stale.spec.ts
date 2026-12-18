// The scenario `stale` of `product/capabilities/set-business.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, signIn } from '../app';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';

/** The second admin's form, open beside the first's. */
let second: Page | undefined;

/** The second admin's page, which the start opened. */
function theSecond(): Page {
    if (!second) {
        throw new Error('the second admin has no form open');
    }
    return second;
}

scenario('set-business/stale', {
    starts: [
        "two admins each have the settings' form open",
        async ({ page, browser }) => {
            await signIn(page, createUser('Ada', 'admin'));
            await page.goto('/settings/edit');
            second = await (await browser.newContext()).newPage();
            await signIn(second, createUser('Bea', 'admin'));
            await second.goto('/settings/edit');
        },
    ],
    steps: [
        [
            'the first renames the business',
            async ({ page }) => {
                await page.getByLabel('Name').fill('Night Shop');
                await page.getByRole('button', { name: 'Save settings' }).click();
                await expect(page).toHaveURL(/\/settings$/);
            },
        ],
        [
            'the second sets the currency',
            async () => {
                expectAnswer('/settings/edit', 409);
                await theSecond().getByLabel('Currency').selectOption('eur');
                await theSecond().getByRole('button', { name: 'Save settings' }).click();
            },
        ],
    ],
    outcome: [
        'the second is told the name changed, the currency did not, and nothing of theirs was saved',
        async () => {
            const form = theSecond();
            await expect(form.locator('[data-slot="stale"]')).toContainText('Changed: Name.');
            await expect(form.getByLabel('Name')).toHaveValue('Night Shop');
            await expect(form.getByLabel('Currency')).toHaveValue('usd');
            await form.goto('/settings');
            await expect(form.locator('[data-field="currency"]')).toHaveText('US dollar');
        },
    ],
});
