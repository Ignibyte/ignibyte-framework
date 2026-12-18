/**
 * What more than one scenario does, or looks for on a page. This file is the
 * app's: write a function here, and import it in a spec from `../shared`.
 */

import { expect, type Locator, type Page } from '@playwright/test';

import { createUser, signIn } from './app';

/** The value the page of a row shows of its field `name`. */
export function shown(page: Page, name: string): Locator {
    return page.locator(`[data-field="${name}"]`);
}

/** Signs a new user in, who adds a task, and lands on its page. */
export async function taskToDo(page: Page): Promise<void> {
    await signIn(page, createUser('Ada'));
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill('Order salt');
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(shown(page, 'status')).toHaveText('Todo');
}

/** Finishes the task of the page, in `minutes`, and says how it went. */
export async function finish(page: Page, minutes: string): Promise<void> {
    await page.getByRole('link', { name: 'Finish task' }).click();
    await page.getByLabel('How').fill('The depot had none.');
    await page.getByLabel('Minutes').fill(minutes);
    await page.getByRole('button', { name: 'Finish task' }).click();
}

/** Adds a task of the signed-in user's, due on `due`, and lands on its page. */
export async function addDueTask(page: Page, title: string, due: string): Promise<void> {
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Due').fill(due);
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
}
