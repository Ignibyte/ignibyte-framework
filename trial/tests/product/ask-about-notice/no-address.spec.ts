// The scenario `no-address` of `product/capabilities/ask-about-notice.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';
import { askAbout, mailedTo, noticeRead } from '../shared';

scenario('ask-about-notice/no-address', {
    starts: ['a visitor reads a notice', async ({ page }) => noticeRead(page, 'The yard shuts')],
    steps: [
        ['ask about it with an address that is no address', async ({ page }) => askAbout(page, 'Otto', 'otto at home')],
    ],
    outcome: [
        'the form says why, keeps what was typed, and nothing is mailed',
        async ({ page }) => {
            await expect(page.locator('#field-email-error')).toBeVisible();
            await expect(page.getByLabel('Question')).toHaveValue('Is the yard open on Sunday?');
            expect(mailedTo('otto at home')).toHaveLength(0);
        },
    ],
});
