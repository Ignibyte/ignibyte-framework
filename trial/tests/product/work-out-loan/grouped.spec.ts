// The scenario `grouped` of `product/capabilities/work-out-loan.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { scenario } from '../scenario';

/** The page that runs no script. */
let server: Page;

/** What is borrowed, the first number the form works out. */
const borrowed = (page: Page) => page.locator('output').first();

/** The price: a billion and more, with cents that round. */
const price = '1234567890.125';

scenario('work-out-loan/grouped', {
    starts: [
        'a visitor has the loan calculator open, and another whose browser runs no script',
        async ({ page, browser }) => {
            await page.goto('/loan');
            server = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
        },
    ],
    steps: [
        [
            'type a price of over a billion and nothing down',
            async ({ page }) => {
                await page.locator('input[name=price]').fill(price);
                await page.locator('input[name=down]').fill('0');
                await expect(borrowed(page)).toHaveText('$1,234,567,890.13');
            },
        ],
        [
            'send the same to the server',
            async () => {
                await server.goto(`/loan?price=${price}&down=0&trade_in=0&rate=6.9&months=60`);
            },
        ],
    ],
    outcome: [
        'both write what is borrowed the same, grouped in thousands',
        async ({ page }) => {
            await expect(borrowed(server)).toHaveText(await borrowed(page).innerText());
            await expect(borrowed(server)).toHaveText('$1,234,567,890.13');
            await server.context().close();
        },
    ],
});
