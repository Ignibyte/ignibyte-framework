/**
 * Light, dark or the system's: what a visitor picks is kept, and is there
 * before the page is.
 */

import { expect, test, type Page } from '../guard';

/** Records the mode the document was in when its body first stood there. */
async function watch(page: Page): Promise<void> {
  await page.addInitScript(() => {
    new MutationObserver((_, observer) => {
      if (document.body) {
        Object.assign(window, { modeAtFirst: document.documentElement.dataset.theme });
        observer.disconnect();
      }
    }).observe(document, { childList: true, subtree: true });
  });
}

/** That mode. */
const modeAtFirst = (page: Page) => page.evaluate(() => (window as unknown as { modeAtFirst?: string }).modeAtFirst);

/** The lightness of the page's ground: near 1 for a light page, near 0 for a dark one. */
const ground = (page: Page) =>
  page.evaluate(() => {
    const paper = document.createElement('canvas').getContext('2d');
    if (!paper) throw new Error('no canvas');
    paper.fillStyle = getComputedStyle(document.body).backgroundColor;
    paper.fillRect(0, 0, 1, 1);
    return (paper.getImageData(0, 0, 1, 1).data[0] ?? 0) / 255;
  });

/** Opens the header's menu of the modes. */
async function open(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Theme' }).click();
  await expect(page.locator('#theme-menu')).toBeVisible();
}

/** Picks `choice` from it. */
async function pick(page: Page, choice: string): Promise<void> {
  await open(page);
  await page.getByRole('button', { name: choice }).click();
  await expect(page.locator('#theme-menu')).toBeHidden();
}

test('dark is drawn at once, kept, and there before the body on every load', async ({ page }) => {
  await watch(page);
  await page.goto('/');
  expect(await ground(page)).toBeGreaterThan(0.9);
  await pick(page, 'Dark');
  await expect.poll(() => ground(page)).toBeLessThan(0.2);
  for (const path of ['/', '/sign-in', '/']) {
    await page.goto(path);
    expect(await modeAtFirst(page), `${path} when its body came`).toBe('dark');
    expect(await ground(page), path).toBeLessThan(0.2);
  }
  // A visit of Tessera's leaves it as it is.
  await page.getByRole('link', { name: 'Sign in' }).click();
  await expect(page).toHaveURL(/\/sign-in$/);
  expect(await ground(page)).toBeLessThan(0.2);
  await open(page);
  await expect(page.getByRole('button', { name: 'Dark', pressed: true })).toBeVisible();
  await expect(page.locator('#theme-menu [aria-pressed="true"]')).toHaveCount(1);
});

test('light is kept under a dark system, and the system is followed as it changes', async ({ page }) => {
  await watch(page);
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto('/');
  expect(await modeAtFirst(page), 'with nothing picked').toBe('dark');
  await pick(page, 'Light');
  await page.goto('/sign-in');
  expect(await modeAtFirst(page), 'with light picked').toBe('light');
  await pick(page, 'System');
  await expect.poll(() => ground(page)).toBeLessThan(0.2);
  await page.emulateMedia({ colorScheme: 'light' });
  await expect.poll(() => ground(page)).toBeGreaterThan(0.9);
  await page.goto('/');
  await open(page);
  await expect(page.getByRole('button', { name: 'System', pressed: true }), 'the system, picked, is kept').toBeVisible();
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false });

  test('the page is as the system is, and no menu offers what nothing would keep', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.goto('/');
    await expect(page.locator('body')).not.toHaveCSS('background-color', 'rgb(255, 255, 255)');
    await expect(page.getByRole('button', { name: 'Theme' })).toBeHidden();
  });
});
