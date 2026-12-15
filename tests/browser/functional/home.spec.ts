/**
 * The shell's home and error pages, under the guard and its region census.
 * Both are generated from the library: the home page answers 200 under a
 * strict policy with the framework version it is given as a prop, and a
 * path with no route answers 404 in the same layout.
 */

import { checkRegions, expect, gotoExpecting, test } from '../guard';

test('the home page renders Welcome in the layout, under a strict policy', async ({ page }) => {
  const response = await page.goto('/');
  expect(response?.status(), 'the status / answers').toBe(200);
  const policy = await response?.headerValue('content-security-policy');
  expect(policy, "the home page's policy").toMatch(/script-src 'nonce-[A-Za-z0-9]+' 'strict-dynamic'/);
  await expect(page).toHaveTitle(/Welcome/);
  await expect(page.getByRole('heading', { level: 1, name: 'Welcome' })).toBeVisible();
  // The `laravelVersion` prop the handler passes, rendered by React.
  await expect(page.locator('[data-region="main"]').getByText('Laravel Rust v0.3.0')).toBeVisible();
  await checkRegions(page);
});

test('a path with no route answers 404 in the layout', async ({ page }) => {
  await gotoExpecting(page, '/no-such-page', 404);
  await expect(page.getByRole('heading', { level: 1, name: '404' })).toBeVisible();
  await expect(page.locator('[data-region="main"] [data-slot="empty-state"]')).not.toBeEmpty();
  await checkRegions(page);
});
