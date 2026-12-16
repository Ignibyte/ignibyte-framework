// The scenario `email-has-an-account` of `product/capabilities/add-member.toml`. This file is the app's: it was
// written once.

import { expect } from '@playwright/test';

import { createUser, person, signIn } from '../app';
import type { User } from '../app';
import { scenario } from '../scenario';

/** Who has an account. */
let grace: User;

scenario('add-member/email-has-an-account', {
    starts: [
        'an admin is signed in, and a person has an account',
        async ({ page }) => {
            grace = createUser('Grace');
            await signIn(page, createUser('Ada', 'admin'));
        },
    ],
    steps: [
        [
            "add someone with that person's email, in capitals",
            async ({ page }) => {
                await page.goto('/staff');
                const form = page.locator('[data-slot="form-view"]');
                await form.getByLabel('Name').fill('Someone else');
                await form.getByLabel('Email').fill(grace.email.toUpperCase());
                await form.getByLabel('Password').fill(person('Else').password);
                await form.getByLabel('Role').selectOption({ label: 'Editor' });
                await form.getByRole('button', { name: 'Add' }).click();
            },
        ],
    ],
    outcome: [
        'the form says the email has an account, and the list has it once',
        async ({ page }) => {
            await expect(page.locator('#field-email-error')).toContainText('has an account');
            await page.goto(`/staff?search=${grace.email}`);
            await expect(page.getByRole('cell', { name: grace.email })).toHaveCount(1);
        },
    ],
});
