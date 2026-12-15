/**
 * The kinds of page the recipes write, each with how to reach it. The
 * `audit` and `visual` projects both walk this list, so a kind cannot be
 * audited and not drawn. There is no surface to walk yet: a recipe that
 * writes a new kind of page adds it here.
 *
 * Each kind makes its own user, so it sees only the rows it made, whatever
 * ran before it. What a kind shows that changes from run to run (the user's
 * email) is in its `masked`.
 */

import { createUser, signIn, submitSignIn } from './account';
import { expect, gotoExpecting, type Locator, type Page } from './guard';

/** One kind of page. */
export interface Kind {
  /** Its name: the test's, and the baseline's file. */
  name: string;
  /** Brings `page` to the kind, as a new user where it needs one. */
  open: (page: Page) => Promise<void>;
  /** What on it changes from run to run. */
  masked?: (page: Page) => Locator[];
}

/** Signs a new user in. */
async function signedIn(page: Page): Promise<void> {
  await signIn(page, createUser('Vera'));
}

/** Creates the one note a kind shows, and lands on its page. */
async function note(page: Page): Promise<void> {
  await signedIn(page);
  await page.goto('/notes/create');
  await page.getByLabel('Title').fill('Groceries');
  await page.getByLabel('Body').fill('Milk, eggs\nand bread');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
}

export const KINDS: readonly Kind[] = [
  { name: 'home', open: async (page) => void (await page.goto('/')) },
  { name: 'not-found', open: async (page) => void (await gotoExpecting(page, '/no-such-page', 404)) },
  { name: 'sign-in', open: async (page) => void (await page.goto('/sign-in')) },
  {
    name: 'sign-in-refused',
    // An address with no account is refused in the same words as a wrong
    // password, and is the same every run.
    open: async (page) => {
      await submitSignIn(page, 'nobody@example.com', 'not-a-password');
      await expect(page.locator('#field-email-error')).toBeVisible();
    },
  },
  {
    name: 'account',
    open: signedIn,
    masked: (page) => [page.locator('[data-region="main"] [data-slot="card-description"]')],
  },
  {
    name: 'page',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/reports');
      await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
    },
  },
  {
    name: 'list-empty',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes');
      await expect(page.locator('[data-slot="empty-state"]')).toBeVisible();
    },
  },
  {
    name: 'list',
    open: async (page) => {
      await note(page);
      await page.goto('/notes');
      await expect(page.getByRole('link', { name: 'Groceries' })).toBeVisible();
    },
  },
  {
    name: 'create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes/create');
      await expect(page.getByLabel('Title')).toBeVisible();
    },
  },
  {
    name: 'create-refused',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes/create');
      await page.getByRole('button', { name: 'Create note' }).click();
      await expect(page.locator('[data-slot="error-summary"]')).toBeFocused();
    },
  },
  { name: 'show', open: note },
  {
    name: 'edit',
    open: async (page) => {
      await note(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Groceries');
    },
  },
  {
    name: 'create-every-type',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/tasks/create');
      await expect(page.getByLabel('Status')).toHaveValue('todo');
    },
  },
];
