/**
 * The visual baselines: every kind of page the recipes write, drawn full
 * page and held to its images in `__screenshots__/`, light and dark. The home
 * is the library's own (`library.spec.ts`). `just visual-update` is the only
 * writer of a baseline, on the server only.
 */

import { expect, test } from '../guard';
import { KINDS, SCHEMES } from '../pages';

for (const colorScheme of SCHEMES) {
  for (const kind of KINDS.filter(({ name }) => name !== 'home')) {
    test(`${kind.name} looks like its ${colorScheme} baseline`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });
      await kind.open(page);
      const name = `${kind.name}-${colorScheme}.png`;
      await expect(page).toHaveScreenshot(name, { fullPage: true, mask: kind.masked?.(page) });
    });
  }
}
