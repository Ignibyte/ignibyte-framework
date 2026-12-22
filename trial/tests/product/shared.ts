/**
 * What more than one scenario does, or looks for on a page. This file is the
 * app's: write a function here, and import it in a spec from `../shared`.
 */

import { expect, type Page } from '@playwright/test';

import { createUser, run, signIn, type User } from './app';
import { createTask, fill, shown } from './pages';

/** Signs a new user in, who adds a task, and lands on its page. */
export async function taskToDo(page: Page): Promise<void> {
    await signIn(page, createUser('Ada'));
    await createTask(page, { title: 'Order salt' });
    await expect(shown(page, 'status')).toHaveText('Todo');
}

/** Posts the form that finishes the task of the page, in `minutes`, which it may refuse. */
export async function finish(page: Page, minutes: string): Promise<void> {
    await page.getByRole('link', { name: 'Finish task' }).click();
    await fill(page, { how: 'The depot had none.', minutes });
    await page.getByRole('button', { name: 'Finish task' }).click();
}

/** Invites `user` as `role` from the staff page, as the admin `page` is signed in as. */
export async function invite(page: Page, user: User, role: string): Promise<void> {
    await page.goto('/staff');
    const form = page.locator('[data-slot="form-view"]');
    await form.getByLabel('Name').fill(user.name);
    await form.getByLabel('Email').fill(user.email);
    await form.getByLabel('Role').selectOption({ label: role });
    await form.getByRole('button', { name: 'Add' }).click();
    await expect(page.getByRole('cell', { name: user.email })).toBeVisible();
}

/** The link of the last invitation mailed to `email`, which the queue's worker sends. */
export function linkFor(email: string): string {
    const sent = run(['queue:work', '--stop-when-empty']).output;
    const mails = sent.split('\n').filter((line) => line.includes(`<${email}>`));
    const link = mails.at(-1)?.match(/https?:\/\/[^\s"\\]+\/invited\/[^\s"\\]+/)?.[0];
    expect(link, `a mail with a link to ${email}`).toBeDefined();
    return link ?? '';
}

/** Opens `link` and chooses `password` there. */
export async function choosePassword(page: Page, link: string, password: string): Promise<void> {
    await page.goto(link);
    await page.getByLabel('Password', { exact: true }).fill(password);
    await page.getByLabel('The password again').fill(password);
    await page.getByRole('button', { name: 'Set the password' }).click();
    await expect(page).toHaveURL(/\/sign-in$/);
}

/** Adds an announcement `title`, written by the member `writer`, and lands on its page. */
export async function announcedBy(page: Page, title: string, writer: string): Promise<void> {
    await page.goto('/announcements/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Written by').selectOption({ label: writer });
    await page.getByRole('button', { name: 'Create announcement' }).click();
    await expect(page).toHaveURL(/\/announcements\/\d+$/);
}

/** The mails the queue sends now to `email`, one line each. */
export function mailedTo(email: string): string[] {
    const sent = run(['queue:work', '--stop-when-empty']).output;
    return sent.split('\n').filter((line) => line.includes(`<${email}>`));
}

/** Opens the page for anyone of a notice an editor posted, titled `title`, signed out. */
export async function noticeRead(page: Page, title: string): Promise<void> {
    await signIn(page, createUser('Nell', 'editor'));
    await page.goto('/announcements/create');
    await page.getByLabel('Title').fill(title);
    await page.getByRole('button', { name: 'Create announcement' }).click();
    await expect(page).toHaveURL(/\/announcements\/\d+$/);
    const id = new URL(page.url()).pathname.split('/').at(-1);
    await page.context().clearCookies();
    await page.goto(`/notices/${id}`);
}

/** Asks about the notice of the page as `name`, from `email`, and for a call `at` a time when it is given. */
export async function askAbout(page: Page, name: string, email: string, at = ''): Promise<void> {
    await page.getByRole('link', { name: 'Ask about it' }).click();
    await page.getByLabel('Name').fill(name);
    await page.getByLabel('Email').fill(email);
    await page.getByLabel('Question').fill('Is the yard open on Sunday?');
    await page.getByLabel('Call at').fill(at);
    await page.getByRole('button', { name: 'Ask about it' }).click();
}

/** Exports the dashboard as the signed-in `page`, lets the queue make it, and gives the
 * address of its file, which the notice in the inbox leads to. */
export async function exportMade(page: Page): Promise<string> {
    await page.goto('/dashboard');
    await page.getByRole('button', { name: 'Export CSV' }).click();
    await expect(page.getByText('The export is being made')).toBeVisible();
    const worked = run(['queue:work', '--stop-when-empty']);
    expect(worked.status, worked.output).toBe(0);
    await page.goto('/inbox');
    const ready = { hasText: 'Export CSV is ready' };
    const notice = page.locator('[data-slot="inbox-list"] li', ready);
    const address = (await notice.first().locator('form').getAttribute('action')) ?? '';
    const token = await page.locator('input[name="_token"]').first().inputValue();
    const form = { _token: token };
    const answer = await page.request.post(address, { form, maxRedirects: 0 });
    const went = new URL(answer.headers()['location'] ?? '', page.url()).pathname;
    expect(went).toMatch(/^\/exports\/\d+$/);
    return went;
}

/** The first day of this month, in UTC, as a date field takes it. */
export function thisMonth(): string {
    const now = new Date();
    const first = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1));
    return first.toISOString().slice(0, 10);
}

/** Opens the form that gives the announcement of the page to an editor. */
export async function assigning(page: Page): Promise<void> {
    await page.getByRole('link', { name: 'Assign' }).click();
    await expect(page).toHaveURL(/\/assign-announcement$/);
}

/** Opens the page of the member `user`, as the admin `page` is signed in as. */
export async function memberPage(page: Page, user: User): Promise<void> {
    await page.goto(`/staff?search=${encodeURIComponent(user.email)}`);
    await page.getByRole('link', { name: user.name, exact: true }).click();
    await expect(page.locator('[data-view="staff/member"]')).toBeVisible();
}

/** Turns the member `user` off, as the admin `page` is signed in as. */
export async function turnOff(page: Page, user: User): Promise<void> {
    await memberPage(page, user);
    await page.getByRole('button', { name: 'Turn off' }).click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click();
    await expect(page.getByRole('button', { name: 'Turn on and invite again' })).toBeVisible();
}
