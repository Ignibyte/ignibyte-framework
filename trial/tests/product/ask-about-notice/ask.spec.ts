// The scenario `ask` of `product/capabilities/ask-about-notice.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { scenario } from '../scenario';
import { askAbout, mailedTo, noticeRead } from '../shared';

scenario('ask-about-notice/ask', {
    starts: ['a visitor reads a notice', async ({ page }) => noticeRead(page, 'The yard opens')],
    steps: [
        [
            'ask about it, with their name and address',
            async ({ page }) => askAbout(page, 'Iona', 'iona@visitor.example'),
        ],
    ],
    outcome: [
        'they are thanked on the notice, the question is kept, and a thank-you mailed',
        async ({ page }) => {
            await expect(page).toHaveURL(/\/notices\/\d+$/);
            await expect(page.getByRole('status')).toContainText('Thank you.');
            await expect(page.locator('[data-region="nav"]')).toHaveCount(0);
            const mails = mailedTo('iona@visitor.example');
            expect(mails.join('\n')).toContain('Thank you for your question');
        },
    ],
});
