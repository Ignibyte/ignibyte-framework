/**
 * The visual baselines: every kind of page the recipes write, drawn full
 * page and held to its image in `__screenshots__/`. `just visual-update`
 * is the only writer of a baseline, on the server only.
 */

import { expect, test } from '../guard';
import { KINDS } from '../pages';

for (const kind of KINDS) {
  test(`${kind.name} looks like its baseline`, async ({ page }) => {
    await kind.open(page);
    await expect(page).toHaveScreenshot(`${kind.name}.png`, { fullPage: true, mask: kind.masked?.(page) });
  });
}
