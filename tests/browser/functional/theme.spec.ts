/**
 * Light, dark or the system's: what a visitor picks is kept, and is there
 * before the page is.
 */

import { expect, test, type Page } from '../guard';

/** Records whether the document was dark when its body first stood there. */
async function watch(page: Page): Promise<void> {
  await page.addInitScript(() => {
    new MutationObserver((_, observer) => {
      if (document.body) {
        Object.assign(window, { darkAtFirst: document.documentElement.classList.contains('dark') });
        observer.disconnect();
      }
    }).observe(document, { childList: true, subtree: true });
  });
}

/** Whether it was. */
const darkAtFirst = (page: Page) => page.evaluate(() => (window as unknown as { darkAtFirst?: boolean }).darkAtFirst);

/** The lightness of the page's ground: near 1 for a light page, near 0 for a dark one. */
const ground = (page: Page) =>
  page.evaluate(() => {
    const paper = document.createElement('canvas').getContext('2d');
    if (!paper) throw new Error('no canvas');
    paper.fillStyle = getComputedStyle(document.querySelector('[data-region="header"]') ?? document.body).backgroundColor;
    paper.fillRect(0, 0, 1, 1);
    return (paper.getImageData(0, 0, 1, 1).data[0] ?? 0) / 255;
  });

/** Picks `choice` from the header's menu. */
async function pick(page: Page, choice: string): Promise<void> {
  await page.getByRole('button', { name: 'Theme' }).click();
  await page.getByRole('menuitemradio', { name: choice }).click();
}

test('dark is drawn at once, kept, and there before the body on every load', async ({ page }) => {
  await watch(page);
  await page.goto('/');
  expect(await ground(page)).toBeGreaterThan(0.9);
  await pick(page, 'Dark');
  await expect.poll(() => ground(page)).toBeLessThan(0.2);
  for (const path of ['/', '/sign-in', '/overview', '/feedback', '/']) {
    await page.goto(path);
    expect(await darkAtFirst(page), `${path} when its body came`).toBe(true);
    expect(await ground(page), path).toBeLessThan(0.2);
  }
  await page.getByRole('button', { name: 'Theme' }).click();
  await expect(page.getByRole('menuitemradio', { name: 'Dark' })).toBeChecked();
});

test('light is kept under a dark system, and the system is followed as it changes', async ({ page }) => {
  await watch(page);
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto('/');
  expect(await darkAtFirst(page), 'with nothing picked').toBe(true);
  await pick(page, 'Light');
  await page.goto('/sign-in');
  expect(await darkAtFirst(page), 'with light picked').toBe(false);
  await pick(page, 'System');
  await expect.poll(() => ground(page)).toBeLessThan(0.2);
  await page.emulateMedia({ colorScheme: 'light' });
  await expect.poll(() => ground(page)).toBeGreaterThan(0.9);
  await page.goto('/');
  await page.getByRole('button', { name: 'Theme' }).click();
  await expect(page.getByRole('menuitemradio', { name: 'System' }), 'the system, picked, is kept').toBeChecked();
});
