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

/** The folders of the templates a page kind draws: the census holds each page to one. */
const DRAWN = ['pages', 'layouts', join('components', 'app'), join('components', 'blocks')];

/** The text of every template in `folder`. */
const texts = (folder: string) => readdirSync(join(VIEWS, folder), { recursive: true, encoding: 'utf8' })
  .filter((file) => file.endsWith('.html'))
  .map((file) => readFileSync(join(VIEWS, folder, file), 'utf8'));

/** The library's components that `text` imports. */
const imported = (text: string) => [...text.matchAll(/"components\.ui\.([a-z-]+)"/g)].map(([, name]) => name!);

test('every component of the library is drawn by a page with a baseline', () => {
  const folder = join('components', 'ui');
  const library = readdirSync(join(VIEWS, folder)).map((file) => file.replace(/\.html$/, ''));
  expect(library.length).toBeGreaterThan(15);
  const drawn = new Set(DRAWN.flatMap(texts).flatMap(imported));
  // A set grows as it is walked, so what a drawn component imports is walked too.
  for (const name of drawn) {
    imported(readFileSync(join(VIEWS, folder, `${name}.html`), 'utf8')).forEach((part) => drawn.add(part));
  }
  // `icons` is the shapes `icon` draws, and no page's to name.
  expect(library.filter((name) => name !== 'icons' && !drawn.has(name))).toEqual([]);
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

  test(`what each opener opens looks like its ${colorScheme} baseline`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await page.goto('/');
    const openers = page.locator('#sample-openers button:is([popovertarget], [commandfor])');
    const ids = await openers.evaluateAll((all) =>
      all.map((one) => one.getAttribute('popovertarget') ?? one.getAttribute('commandfor') ?? ''));
    expect(ids).toHaveLength(5);
    for (const [at, id] of ids.entries()) {
      await openers.nth(at).click();
      const opened = page.locator(`#${id}`);
      const box = opened.locator('.modal-box');
      await expect.soft((await box.count()) > 0 ? box : opened).toHaveScreenshot(`open-${id}-${colorScheme}.png`);
      await page.keyboard.press('Escape');
    }
  });
}
