// The scenario `without-script` of `product/capabilities/work-out-loan.toml`. This file is the app's: it
// was written once.

import { expect, type Page } from '@playwright/test';

import { scenario } from '../scenario';

let page: Page;

scenario('work-out-loan/without-script', {
    starts: [
        "a visitor's browser runs no script",
        async ({ browser }) => {
            const context = await browser.newContext({ javaScriptEnabled: false });
            page = await context.newPage();
            await page.goto('/loan');
        },
    ],
    steps: [
        [
            'send the form with the price, the down payment, the rate and the months',
            async () => {
                await page.locator('input[name=price]').fill('30000');
                await page.locator('input[name=down]').fill('5000');
                await page.locator('input[name=rate]').fill('0');
                await page.locator('input[name=months]').fill('50');
                await page.getByRole('button', { name: 'Work it out' }).click();
                await page.waitForURL(/price=30000/);
                await expect(page.locator('output').last()).toHaveText('$500.00');
            },
        ],
        [
            'ask for a rate that is no number',
            async () => {
                await page.goto('/loan?price=20000&down=2000&rate=x&months=60');
            },
        ],
    ],
    outcome: [
        'the server works the payment out, and a rate that is no number is the default',
        async () => {
            await expect(page.locator('output')).toHaveText(['$18,000.00', '$355.57']);
            await expect(page.locator('input[name=rate]')).toHaveValue('6.9');
            await expect(page.getByText('cover the price')).toBeHidden();
            await page.context().close();
        },
    ],
});
