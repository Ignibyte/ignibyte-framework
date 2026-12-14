/**
 * The trial app's home page, under the guard: it answers 200 with a strict
 * policy, the React page `Welcome` renders (its heading and the framework
 * version it is given as a prop), and the page reports no violation, console
 * error or uncaught error.
 */

import { expect, test } from '../guard';

test('the home page renders Welcome under a strict policy', async ({ page }) => {
  const response = await page.goto('/');
  expect(response?.status(), 'the status / answers').toBe(200);
  const policy = await response?.headerValue('content-security-policy');
  expect(policy, "the home page's policy").toMatch(/script-src 'nonce-[A-Za-z0-9]+' 'strict-dynamic'/);
  await expect(page).toHaveTitle(/Laravel/);
  await expect(page.getByRole('heading', { name: "Let's get started" })).toBeVisible();
  // The `laravelVersion` prop the handler passes, rendered by React.
  await expect(page.getByText('Laravel Rust v0.3.0')).toBeVisible();
});
