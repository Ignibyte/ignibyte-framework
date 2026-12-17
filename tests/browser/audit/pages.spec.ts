/**
 * The accessibility audit: every kind of page the recipes write, held to
 * WCAG 2.1 A and AA drawn light and dark, and the engine held to a planted case.
 */

import { createUser, openUserMenu, signIn } from '../account';
import { report, scan } from '../audit';
import { viewOf } from '../census';
import { expect, test } from '../guard';
import { KINDS, SCHEMES } from '../pages';

for (const colorScheme of SCHEMES) {
  for (const kind of KINDS) {
    test(`${kind.name} has no WCAG 2.1 A or AA violation, drawn ${colorScheme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });
      await kind.open(page);
      expect(await viewOf(page), 'the page that is open').toBe(kind.shows);
      expect(report(kind.name, await scan(page))).toEqual([]);
    });
  }

  test(`the drawer and the menus have none while open, drawn ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    await signIn(page, createUser('Vera'));
    await openUserMenu(page);
    expect(report('the user menu', await scan(page))).toEqual([]);
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Theme' }).click();
    await expect(page.locator('#theme-menu')).toBeVisible();
    expect(report('the theme menu', await scan(page))).toEqual([]);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Open the menu' }).click();
    await expect(page.locator('#nav')).toBeVisible();
    expect(report('the drawer', await scan(page))).toEqual([]);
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

test('the audit names words on an image, whose contrast it cannot measure', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('heading', { level: 1 }).evaluate((heading) => {
    heading.style.backgroundImage = 'linear-gradient(white, black)';
  });
  const lines = report('planted', await scan(page));
  expect(lines).toHaveLength(1);
  expect(lines[0]).toContain('planted: [color-contrast]');
});
