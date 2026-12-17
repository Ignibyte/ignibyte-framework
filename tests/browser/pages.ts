/**
 * The kinds of page the recipes write, each with how to reach it. The
 * `audit` and `visual` projects both walk this list, so a kind cannot be
 * audited and not drawn.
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
  /** The page it shows, as the surface names it. */
  shows: string;
  /** Brings `page` to the kind, as a new user where it needs one. */
  open: (page: Page) => Promise<void>;
  /** What on it changes from run to run. */
  masked?: (page: Page) => Locator[];
}

/** The modes a page is drawn in. */
export const SCHEMES = ['light', 'dark'] as const;

export const KINDS: readonly Kind[] = [
  { name: 'home', shows: 'welcome', open: async (page) => void (await page.goto('/')) },
  { name: 'not-found', shows: 'error', open: async (page) => void (await gotoExpecting(page, '/no-such-page', 404)) },
  { name: 'sign-in', shows: 'sign-in', open: async (page) => void (await page.goto('/sign-in')) },
  {
    name: 'sign-in-refused',
    shows: 'sign-in',
    open: async (page) => {
      await submitSignIn(page, 'nobody@example.com', 'not-a-password');
      await expect(page.locator('[data-error-summary]')).toBeFocused();
    },
  },
  {
    name: 'account',
    shows: 'account',
    open: async (page) => {
      await signIn(page, createUser('Vera'));
      await expect(page.getByRole('heading', { level: 1, name: 'Account' })).toBeVisible();
    },
    masked: (page) => [page.getByRole('main').getByText(/@example\.com$/)],
  },
  {
    name: 'page',
    shows: 'reports',
    open: async (page) => {
      await signIn(page, createUser('Vera'));
      await page.goto('/reports');
    },
  },
  {
    name: 'page-for-a-role',
    shows: 'upkeep',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/upkeep');
    },
  },
  {
    name: 'forbidden',
    shows: 'error',
    open: async (page) => {
      await signIn(page, createUser('Vera'));
      await gotoExpecting(page, '/upkeep', 403);
    },
  },
  { name: 'layout-of-its-own', shows: 'guide', open: async (page) => void (await page.goto('/guide')) },
];
