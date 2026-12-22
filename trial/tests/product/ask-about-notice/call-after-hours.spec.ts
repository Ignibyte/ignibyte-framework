// The scenario `call-after-hours` of `product/capabilities/ask-about-notice.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { field, fieldError, fill } from '../pages';
import { scenario } from '../scenario';
import { askAbout, noticeRead } from '../shared';

scenario('ask-about-notice/call-after-hours', {
    starts: ['a visitor reads a notice', async ({ page }) => noticeRead(page, 'The yard is dark')],
    steps: [
        [
            'ask about it, and for a call a minute after the desk closes',
            async ({ page }) => askAbout(page, 'Lena', 'lena@visitor.example', '18:01'),
        ],
    ],
    outcome: [
        'the form says when the desk calls and keeps the time, and takes its last minute',
        async ({ page }) => {
            await expect(fieldError(page, 'call_at')).toContainText('outside 08:00 to 18:00');
            await expect(field(page, 'call_at')).toHaveValue('18:01');
            await fill(page, { call_at: '18:00' });
            await page.getByRole('button', { name: 'Ask about it' }).click();
            await expect(page.getByRole('status')).toContainText('Thank you.');
        },
    ],
});
