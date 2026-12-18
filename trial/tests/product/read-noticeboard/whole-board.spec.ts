// The scenario `whole-board` of `product/capabilities/read-noticeboard.toml`. This file is the app's: it was
// written once. Write what each step does in place of `unwritten`; the names are the model's.
// A step is `async ({ page }) => { … }`, with Playwright's `page`. `../app` signs users in and runs commands, and
// `../guard` expects an error's answer.

import { expect } from '@playwright/test';

import { createUser, signIn, signOut } from '../app';
import { scenario } from '../scenario';

/** The id of the announcement with a cost, which the start finds. */
let id = '';

/** What the feed answered, as JSON and as XML. */
const answers = { json: '', xml: '' };

scenario('read-noticeboard/whole-board', {
    starts: [
        'an admin has posted announcements, one with a cost',
        async ({ page }) => {
            await signIn(page, createUser('Nell', 'admin'));
            await page.goto('/announcements/create');
            await page.getByLabel('Title').fill('Boiler serviced <Tuesday>');
            await page.getByLabel('Body').fill('Heat is back & on.');
            await page.getByLabel('Urgent').check();
            await page.getByLabel('Cost').fill('8765.43');
            await page.getByRole('button', { name: 'Create announcement' }).click();
            await expect(page).toHaveURL(/\/announcements\/\d+$/);
            id = new URL(page.url()).pathname.replace('/announcements/', '');
            await signOut(page);
        },
    ],
    steps: [
        [
            'ask for the feed as JSON',
            async ({ page }) => {
                const answer = await page.request.get(`/api/v1/notices/${id}`);
                expect(answer.status()).toBe(200);
                answers.json = await answer.text();
            },
        ],
        [
            'ask for it as XML',
            async ({ page }) => {
                const answer = await page.request.get('/feeds/notices.xml?urgent=true');
                expect(answer.status()).toBe(200);
                expect(answer.headers()['content-type']).toContain('application/xml');
                answers.xml = await answer.text();
            },
        ],
    ],
    outcome: [
        'both list the announcements with their title, body and urgency, and no cost',
        async () => {
            expect(JSON.parse(answers.json)).toEqual({
                id: Number(id),
                title: 'Boiler serviced <Tuesday>',
                body: 'Heat is back & on.',
                urgent: true,
            });
            expect(answers.xml).toContain(`<announcement id="${id}">`);
            expect(answers.xml).toContain('<title>Boiler serviced &lt;Tuesday&gt;</title>');
            expect(answers.xml).toContain('<body>Heat is back &amp; on.</body>');
            expect(answers.json + answers.xml).not.toContain('8765');
        },
    ],
});
