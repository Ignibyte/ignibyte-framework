/**
 * The accessibility audit: every kind of page the recipes write, held to
 * WCAG 2.1 A and AA, and the engine held to a planted case.
 */

import { report, scan } from '../audit';
import { expect, test } from '../guard';
import { KINDS } from '../pages';

for (const kind of KINDS) {
  test(`${kind.name} has no WCAG 2.1 A or AA violation`, async ({ page }) => {
    await kind.open(page);
    expect(report(kind.name, await scan(page))).toEqual([]);
  });
}

test('the audit names an image with no text alternative', async ({ page }) => {
  await page.goto('/');
  await page.locator('[data-region="main"]').evaluate((main) => {
    main.append(document.createElement('img'));
  });
  const lines = report('planted', await scan(page));
  expect(lines).toHaveLength(1);
  expect(lines[0]).toContain('planted: [image-alt]');
  expect(lines[0]).toContain('img');
});
