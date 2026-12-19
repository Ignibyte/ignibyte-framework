// The scenario `worked-out` of `product/capabilities/work-out-loan.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { scenario } from '../scenario';

let asked = 0;

/** The monthly payment, the last number the form works out. */
const payment = (page: Page) => page.locator('output').last();

/** Types each of `values` into the field of its name. */
async function type(page: Page, values: Record<string, string>): Promise<void> {
    for (const [name, value] of Object.entries(values)) {
        await page.locator(`input[name=${name}]`).fill(value);
    }
}

scenario('work-out-loan/worked-out', {
    starts: [
        'a visitor has the loan calculator open',
        async ({ page }) => {
            await page.goto('/loan');
            await expect(page.locator('output').last()).toHaveText('$355.57');
            page.on('request', () => {
                asked += 1;
            });
        },
    ],
    steps: [
        [
            'type the price, the down payment, the rate and the months',
            async ({ page }) => {
                await type(page, { price: '30000', down: '5000', rate: '0' });
                await type(page, { months: '50' });
                await expect(payment(page)).toHaveText('$500.00');
                await type(page, { price: '20000', down: '2000', rate: '6.9' });
                await type(page, { months: '60' });
            },
        ],
        [
            'make the down payment and the trade-in cover the price',
            async ({ page }) => {
                await expect(page.locator('output').last()).toHaveText('$355.57');
                await expect(page.getByText('cover the price')).toBeHidden();
                await type(page, { price: '1000', down: '600', trade_in: '500' });
            },
        ],
    ],
    outcome: [
        'each payment shows as it is typed, with no request; a loan of nothing says so',
        async ({ page }) => {
            await expect(page.locator('output')).toHaveText(['$0.00', '$0.00']);
            const covered = 'The down payment and the trade-in cover the price.';
            await expect(page.getByText(covered)).toBeVisible();
            expect(asked).toBe(0);
        },
    ],
});
