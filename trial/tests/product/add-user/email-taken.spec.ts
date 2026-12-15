// The scenario `email-taken` of `product/capabilities/add-user.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { addUser, createUser, type Ran } from '../app';
import { scenario } from '../scenario';

const ada = createUser('Ada');
let again: Ran;

scenario('add-user/email-taken', {
    starts: [
        'an account has the email',
        async () => {
            expect(ada.email).toContain('@');
            await Promise.resolve();
        },
    ],
    steps: [
        [
            'run user:create with the same email',
            async () => {
                again = addUser(ada);
                await Promise.resolve();
            },
        ],
    ],
    outcome: [
        'the command fails and says the email is taken',
        async () => {
            expect(again.status).toBe(1);
            expect(again.output).toContain(ada.email);
            await Promise.resolve();
        },
    ],
});
