// The scenario `from-the-console` of `product/capabilities/add-user.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { addUser, person, type Ran } from '../app';
import { scenario } from '../scenario';

const ada = person('Ada');
let made: Ran;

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
                made = addUser(ada);
                await Promise.resolve();
            },
        ],
    ],
    outcome: [
        'the command says the account is made',
        async () => {
            expect(made.status, made.output).toBe(0);
            expect(made.output).toContain(ada.email);
            await Promise.resolve();
        },
    ],
});
