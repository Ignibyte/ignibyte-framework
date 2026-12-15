// The scenario `from-the-console` of `product/capabilities/add-user.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { addUser, person, signIn } from '../app';
import { scenario } from '../scenario';

const ada = person('Ada');

scenario('add-user/from-the-console', {
    starts: [
        'no account has the email',
        async () => {
            // `person` gives an email no run had before.
            expect(ada.email).toContain('@');
            await Promise.resolve();
        },
    ],
    steps: [
        [
            'run user:create with the email and a password',
            async () => {
                const ran = addUser(ada);
                expect(ran.status, ran.output).toBe(0);
                await Promise.resolve();
            },
        ],
    ],
    outcome: [
        'the person signs in with them',
        async ({ page }) => {
            await signIn(page, ada);
            await expect(page.locator('[data-region="header"]')).toContainText('Ada');
        },
    ],
});
