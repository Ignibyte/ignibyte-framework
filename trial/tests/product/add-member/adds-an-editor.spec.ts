// The scenario `adds-an-editor` of `product/capabilities/add-member.toml`. This file is the app's: it was
// written once.

import { expect, type Page } from '@playwright/test';

import { createUser, person, signIn, signOut } from '../app';
import { scenario } from '../scenario';

/** Who is added. */
const grace = person('Grace');

/** Fills the form that adds someone, and sends it. */
async function add(page: Page, name: string, email: string, password: string, role: string): Promise<void> {
    const form = page.locator('[data-slot="form-view"]');
    await form.getByLabel('Name').fill(name);
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill(password);
    await form.getByLabel('Role').selectOption({ label: role });
    await form.getByRole('button', { name: 'Add' }).click();
}

scenario('add-member/adds-an-editor', {
    starts: [
        'an admin is signed in',
        async ({ page }) => {
            await signIn(page, createUser('Ada', 'admin'));
        },
    ],
    steps: [
        [
            'add a person as an editor',
            async ({ page }) => {
                await page.locator('[data-region="nav"]').getByRole('link', { name: 'Staff' }).click();
                await add(page, grace.name, grace.email, grace.password, 'Editor');
                await expect(page.getByRole('cell', { name: grace.email })).toBeVisible();
            },
        ],
    ],
    outcome: [
        'they sign in, and may do what an editor may',
        async ({ page }) => {
            await signOut(page);
            await signIn(page, grace);
            await page.goto('/handover');
            await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
        },
    ],
});
