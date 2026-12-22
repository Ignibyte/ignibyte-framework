/**
 * What each role is offered, and what it is answered: no link leads to a
 * 403, no control is there for an action its route would refuse, and the
 * header says the role.
 */

import { createUser, signIn } from '../account';
import { checkRegions, expect, gotoExpecting, test, type Page } from '../guard';

/** Each role, with its label, the pages it may open and the ones it may not. */
const ROLES = [
  {
    role: 'admin', label: 'Admin', links: ['Announcements', 'Upkeep', 'Urgent announcements', 'Staff'],
    refused: ['/handover'], actions: ['Assign', 'Pass on', 'Edit', 'Delete'],
  },
  {
    role: 'editor', label: 'Editor', links: ['Announcements', 'Handover', 'Urgent announcements'],
    refused: ['/upkeep', '/staff'], actions: ['Edit'],
  },
  {
    role: undefined, label: undefined, links: ['Announcements'],
    refused: ['/upkeep', '/staff', '/handover', '/urgent-announcements', '/announcements/create'], actions: [],
  },
] as const;

/** The links of the nav that only some may follow, and the shared list's. */
const BY_ROLE = /^(Announcements|Handover|Staff|Upkeep|Urgent announcements)$/;

/** Posts an announcement as a new editor, and answers its path. */
async function posted(page: Page): Promise<string> {
  await signIn(page, createUser('Ada', 'editor'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('Close the gate');
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  return new URL(page.url()).pathname;
}

for (const { role, label, links, refused, actions } of ROLES) {
  test(`${role ?? 'a user with no role'} is offered what they may do and nothing else`, async ({ page }) => {
    const path = await posted(page);
    await page.context().clearCookies();
    await signIn(page, createUser('Grace', role));

    const header = page.locator('[data-region="header"]');
    await expect(header.getByRole('button', { name: 'Grace' })).toBeVisible();
    await expect(page.locator('#user-menu').getByText(/^(Admin|Editor)$/)).toHaveText(label === undefined ? [] : [label]);
    const nav = page.locator('[data-region="nav"]');
    await expect(nav.getByRole('link', { name: BY_ROLE })).toHaveText([...links]);
    const followed = await nav.getByRole('link').evaluateAll((all) => all.map((one) => one.getAttribute('href') ?? ''));
    for (const href of followed) {
      const answer = await page.goto(href);
      expect(answer?.status(), href).toBe(200);
    }

    await page.goto(path);
    await checkRegions(page);
    const offered = page.locator('[data-slot="actions"]').locator('a, button');
    await expect(offered).toHaveText([...actions]);
    await page.goto('/announcements');
    await expect(page.getByRole('link', { name: 'New announcement' })).toHaveCount(role === undefined ? 0 : 1);
    for (const closed of refused) {
      await gotoExpecting(page, closed, 403);
    }
  });
}

test('a field that refers to a member offers the users with a role, and the list names and filters by them', async ({ page }) => {
  const stamp = Date.now().toString(36);
  const writer = createUser(`Writer${stamp}`, 'editor');
  createUser(`Nobody${stamp}`);
  await signIn(page, createUser('Ada', 'admin'));
  await page.goto('/announcements/create');
  const written = page.getByLabel('Written by');
  await expect(written.getByRole('option', { name: writer.name })).toHaveCount(1);
  await expect(written.getByRole('option', { name: `Nobody${stamp}` })).toHaveCount(0);
  await page.getByLabel('Title').fill(`Signed ${stamp}`);
  await written.selectOption({ label: writer.name });
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  await expect(page.getByText(writer.name)).toBeVisible();
  await page.goto('/announcements');
  await page.getByLabel('Written by').selectOption({ label: writer.name });
  await page.getByRole('button', { name: 'Search' }).click();
  const rows = page.locator('tbody tr');
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText(`Signed ${stamp}`);
  await expect(rows.first()).toContainText(writer.name);
});
