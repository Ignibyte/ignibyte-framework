/**
 * Users for the specs: made by the app's own command, and signed in through
 * its own form. Adapted from rustal-nextgen's suite.
 */

import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { expect, type Page } from './guard';
import { binary, environment, trial } from './trial';

/** A user a spec made. */
export interface User {
  name: string;
  email: string;
  password: string;
}

/**
 * Makes a user named `name`, of the role named `role` when it is given, with `user:create`, the password on standard
 * input. The email and the password are new each run, so a run never meets
 * the user of an earlier one.
 */
export function createUser(name: string, role?: string): User {
  const tag = randomBytes(6).toString('hex');
  const user = { name, email: `${name.toLowerCase()}-${tag}@example.com`, password: randomBytes(12).toString('hex') };
  const run = runCreate(user, role);
  if (run.status !== 0) {
    throw new Error(`user:create ${user.email} exited ${run.status}: ${run.stderr}`);
  }
  return user;
}

/** Runs `user:create` for `user`, and returns its exit status and what it printed. */
export function runCreate(user: User, role?: string): { status: number | null; stdout: string; stderr: string } {
  const run = spawnSync(binary, ['user:create', user.email, '--name', user.name, ...(role === undefined ? [] : ['--role', role])], {
    cwd: trial,
    env: { ...process.env, ...environment() },
    input: `${user.password}\n`,
    encoding: 'utf8',
  });
  return { status: run.status, stdout: run.stdout, stderr: run.stderr };
}

/** Someone with no account yet: a new email and password each run. */
export function person(name: string): User {
  const tag = randomBytes(6).toString('hex');
  return { name, email: `${name.toLowerCase()}-${tag}@example.com`, password: randomBytes(12).toString('hex') };
}

/**
 * The address, path and query, of the last link to choose a password that was mailed
 * to `email`, which the queue's worker sends by the log mailer. The suite has one
 * worker, so no other test takes the mail first.
 */
export function linkMailedTo(email: string): string {
  const ran = spawnSync(binary, ['queue:work', '--stop-when-empty'], {
    cwd: trial,
    env: { ...process.env, ...environment(), MAIL_MAILER: 'log', QUEUE_CONNECTION: 'database', LOG_LEVEL: 'info' },
    encoding: 'utf8',
  });
  const mails = `${ran.stdout}${ran.stderr}`.split('\n').filter((line) => line.includes(`<${email}>`));
  const link = mails.at(-1)?.match(/https?:\/\/[^\s"\\]+\/invited\/[^\s"\\]+/)?.[0];
  expect(link, `a link mailed to ${email}`).toBeDefined();
  const url = new URL(link ?? 'http://nowhere/');
  return `${url.pathname}${url.search}`;
}

/** Opens `link` and chooses `password` there, which leads to the sign-in form. */
export async function choosePassword(page: Page, link: string, password: string): Promise<void> {
  await page.goto(link);
  await page.getByLabel('Password', { exact: true }).fill(password);
  await page.getByLabel('The password again').fill(password);
  await page.getByRole('button', { name: 'Set the password' }).click();
  await expect(page).toHaveURL(/\/sign-in$/);
  await expect(page.getByText('Your password is set: sign in with it.')).toBeVisible();
}

/** Fills the sign-in form with `email` and `password`, and sends it. */
export async function submitSignIn(page: Page, email: string, password: string): Promise<void> {
  await page.goto('/sign-in');
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Password').fill(password);
  await page.getByRole('main').getByRole('button', { name: 'Sign in' }).click();
}

/** Signs `user` in, and waits for their account page. */
export async function signIn(page: Page, user: User): Promise<void> {
  await submitSignIn(page, user.email, user.password);
  await expect(page).toHaveURL(/\/account$/);
}

/** Opens the menu of the signed-in user, in the header. */
export async function openUserMenu(page: Page): Promise<void> {
  await page.locator('[data-region="header"] [popovertarget="user-menu"]').click();
  await expect(page.locator('#user-menu')).toBeVisible();
}

/** Signs the user out, from the menu in the header. */
export async function signOut(page: Page): Promise<void> {
  await openUserMenu(page);
  await page.getByRole('button', { name: 'Sign out' }).click();
  await expect(page).toHaveURL(/\/sign-in$/);
}
