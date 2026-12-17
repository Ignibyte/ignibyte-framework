/**
 * How Tessera turns a page: a link of the same layout replaces the regions it
 * asks for and leaves the rest of the page as it stands, and a sign-in draws
 * the whole page again.
 */

import { createUser, signIn, signOut, type User } from '../account';
import { checkRegions, expect, gotoExpecting, test, type Page } from '../guard';

let ada: User;

test.beforeAll(() => {
  ada = createUser('Ada');
});

/** Marks the document and its header, so a page drawn again is told by the mark's loss. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    document.documentElement.dataset.mark = 'kept';
    document.querySelector<HTMLElement>('[data-region="header"]')!.dataset.mark = 'kept';
  });
}

/** A request of Tessera's: the targets it asks for, and what it was answered with. */
interface Visit {
  path: string;
  targets: string | undefined;
  type: string | undefined;
}

/** Collects each request of Tessera's that `page` makes from now on. */
function visits(page: Page): Visit[] {
  const seen: Visit[] = [];
  page.on('response', (response) => {
    const headers = response.request().headers();
    if (headers['tessera-request'] !== undefined) {
      const { pathname } = new URL(response.url());
      seen.push({ path: pathname, targets: headers['tessera-targets'], type: response.headers()['content-type'] });
    }
  });
  return seen;
}

test('a link of the same layout replaces its region and leaves the rest', async ({ page }) => {
  await page.goto('/');
  await mark(page);
  const seen = visits(page);
  await page.locator('[data-region="header"]').getByRole('link', { name: 'Sign in' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Sign in' })).toBeVisible();
  await expect(page).toHaveURL(/\/sign-in$/);
  await expect(page).toHaveTitle(/^Sign in/);
  await expect(page.locator('html')).toHaveAttribute('data-mark', 'kept');
  await expect(page.locator('[data-region="header"]')).toHaveAttribute('data-mark', 'kept');
  expect(seen).toEqual([{ path: '/sign-in', targets: 'main', type: 'text/vnd.tessera+html; charset=utf-8' }]);
  await checkRegions(page);
});

test('the nav says which page is open after a visit, and after Back', async ({ page }) => {
  await signIn(page, ada);
  const current = page.locator('[data-region="nav"] [aria-current="page"]');
  await expect(current, 'the account is in no nav').toHaveCount(0);
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Home' }).click();
  await expect(current).toHaveText('Home');
  await page.goBack();
  await expect(current).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 1, name: 'Account' })).toBeVisible();
});

test('a sign-in and a sign-out draw the whole page again', async ({ page }) => {
  await page.goto('/sign-in');
  await mark(page);
  await page.getByLabel('Email').fill(ada.email);
  await page.getByLabel('Password').fill(ada.password);
  await page.getByRole('main').getByRole('button', { name: 'Sign in' }).click();
  await expect(page).toHaveURL(/\/account$/);
  await expect(page.locator('[data-region="header"]')).toContainText('Ada');
  await expect(page.locator('[data-region="header"]')).not.toHaveAttribute('data-mark');
  // The page that was drawn in place is as good as one that was loaded: a link of it replaces a region.
  await mark(page);
  await page.locator('[data-region="nav"]').getByRole('link', { name: 'Home' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
  await expect(page.locator('[data-region="header"]')).toHaveAttribute('data-mark', 'kept');
  await signOut(page);
  await expect(page.locator('[data-region="header"]')).not.toContainText('Ada');
});

test('a page that is not there says so, in the layout', async ({ page }) => {
  await gotoExpecting(page, '/no-such-page', 404);
  await expect(page.getByRole('heading', { level: 1, name: '404' })).toBeVisible();
  await expect(page.locator('[data-region="nav"]')).toBeVisible();
});

test('a card that replaces a list does not flash a ring as it arrives', async ({ page }) => {
  await signIn(page, ada);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Seen at once');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks(\/\d+)?$/);
  await page.goto('/tasks');
  // Each frame's outline of the card the link brings, for as long as one could fade.
  const outlines = page.evaluate(
    () =>
      new Promise<string[]>((done) => {
        const seen = new Set<string>();
        let first: number | undefined;
        const look = (now: number) => {
          const card = document.querySelector('[data-region="main"] .card');
          if (card) {
            first ??= now;
            seen.add(getComputedStyle(card).outlineColor);
          }
          if (first !== undefined && now - first > 300) {
            done([...seen]);
          } else {
            requestAnimationFrame(look);
          }
        };
        requestAnimationFrame(look);
      }),
  );
  await page.getByRole('link', { name: 'Seen at once' }).click();
  expect(await outlines).toEqual(['rgba(0, 0, 0, 0)']);
});
