/**
 * The library's baselines: each part of the trial's home, which shows every
 * component in each of its forms, light and dark. The layout's own components
 * are in `layout.spec.ts` and the page kinds.
 */

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test } from '../guard';
import { SCHEMES } from '../pages';
import { trial } from '../trial';

const VIEWS = join(trial, 'resources', 'views');

/** The templates a baseline shows. */
const DRAWN = ['welcome.html', 'layouts/app.html', 'auth/sign-in.html', 'account.html', 'error.html'];

test('every component of the library is drawn by a page with a baseline', () => {
  const pages = DRAWN.map((name) => readFileSync(join(VIEWS, name), 'utf8')).join('\n');
  const library = readdirSync(join(VIEWS, 'components', 'ui')).map((file) => file.replace(/\.html$/, ''));
  expect(library.length).toBeGreaterThan(15);
  // `icons` is the shapes `icon` draws, and no page's to name.
  expect(library.filter((name) => name !== 'icons' && !pages.includes(`"components.ui.${name}"`))).toEqual([]);
});

for (const colorScheme of SCHEMES) {
  test(`each component looks like its ${colorScheme} baseline`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await page.goto('/');
    const samples = page.locator('section[id^="sample-"]');
    const names = await samples.evaluateAll((all) => all.map((one) => one.id.replace('sample-', '')));
    expect(names.length).toBeGreaterThan(8);
    for (const name of names) {
      await expect.soft(page.locator(`#sample-${name}`)).toHaveScreenshot(`${name}-${colorScheme}.png`);
    }
  });
}
