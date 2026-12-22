// The scenario `link-out-of-date` of `product/capabilities/add-member.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, person, signIn, signOut } from '../app';
import { travel, travelBack } from '../clock';
import { expectAnswer } from '../guard';
import { scenario } from '../scenario';
import { invite, linkFor } from '../shared';

/** How long an invitation lasts, in seconds. */
const DAY = 86_400;

/** Who is invited. */
const ivy = person('Ivy');

/** The link they were mailed, which every step opens as it is. */
let link = '';

/** What opening the link answered, in order. */
const answers: (number | undefined)[] = [];

/** Opens the link, and keeps what it answered. */
async function open(page: Page): Promise<void> {
    answers.push((await page.goto(link))?.status());
}

scenario('add-member/link-out-of-date', {
    starts: [
        'a person was invited, and has not opened their link',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
            const before = Math.floor(Date.now() / 1000);
            await invite(page, ivy, 'Editor');
            const after = Math.floor(Date.now() / 1000);
            await signOut(page);
            link = linkFor(ivy.email);
            const ends = Number(new URL(link).searchParams.get('expires'));
            expect(ends).toBeGreaterThanOrEqual(before + DAY);
            expect(ends).toBeLessThanOrEqual(after + DAY);
        },
    ],
    steps: [
        [
            'open the link a minute before its day ends',
            async ({ page }) => {
                await travel(DAY - 60);
                await open(page);
                await expect(page.getByLabel('Password', { exact: true })).toBeVisible();
            },
        ],
        [
            'open the same link a minute after',
            async ({ page }) => {
                await travel(120);
                expectAnswer(link, 403);
                await open(page);
            },
        ],
    ],
    outcome: [
        'it is refused, and says why; while its day lasts, the same link opens',
        async ({ page }) => {
            await expect(page.getByText('This link was used or is out of date.')).toBeVisible();
            await expect(page.getByLabel('Password', { exact: true })).toHaveCount(0);
            // The clock alone refused it: on the day it was sent, it is still good.
            await travelBack();
            await open(page);
            await expect(page.getByLabel('Password', { exact: true })).toBeVisible();
            expect(answers).toEqual([200, 403, 200]);
        },
    ],
});
