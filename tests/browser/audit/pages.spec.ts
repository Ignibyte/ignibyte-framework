/**
 * The accessibility audit: every kind of page the recipes write, held to
 * WCAG 2.1 A and AA, and the engine held to a planted case.
 */

import { report, scan } from '../audit';
import { componentOf } from '../census';
import { expect, test } from '../guard';
import { KINDS } from '../pages';

for (const kind of KINDS) {
  test(`${kind.name} has no WCAG 2.1 A or AA violation`, async ({ page }) => {
    await kind.open(page);
    // The kind shows the page it says it does, so the census counts what is audited.
    // Inertia names its page once it has mounted, so the check waits for it.
    await expect.poll(() => componentOf(page), `the page ${kind.name} opens`).toBe(kind.component);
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
