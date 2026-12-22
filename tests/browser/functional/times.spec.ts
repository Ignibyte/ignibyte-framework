/**
 * A time of day: typed in the browser's own control, posted and shown as it was typed
 * whatever the zone (the suite's is `America/Chicago`), kept by the database to the minute,
 * and refused by the server when it is no `HH:MM`. An inquiry's `call_at` is optional and
 * has a check of the trial's, from 08:00 to 18:00.
 */

import { randomBytes } from 'node:crypto';

import { createUser, signIn } from '../account';
import { expect, expectAnswer, test } from '../guard';
import type { Page } from '../guard';

const NO_TIME = 'The call at field must be a time of day, such as 09:30.';

/** Has a visitor ask about a new notice once for each of `times`, and gives the tag that finds the inquiries. */
async function asked(page: Page, times: string[]): Promise<string> {
  const tag = randomBytes(6).toString('hex');
  await signIn(page, createUser('Vera', 'admin'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('The yard floods');
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  const notice = new URL(page.url()).pathname.replace('/announcements/', '/notices/');
  for (const [nth, time] of times.entries()) {
    await page.goto(`${notice}/ask-about-notice`);
    await page.getByLabel('Name').fill(`Visitor ${nth + 1}`);
    await page.getByLabel('Email').fill('ida@example.test');
    await page.getByLabel('Question').fill(tag);
    await page.getByLabel('Call at').fill(time);
    await page.getByRole('button', { name: 'Ask about it' }).click();
    await expect(page).toHaveURL(new RegExp(`${notice}$`));
  }
  return tag;
}

/** Opens the edit form of the one inquiry `tag` finds, and gives its address. */
async function editing(page: Page, tag: string): Promise<string> {
  await page.goto(`/inquiries?search=${tag}`);
  await page.getByRole('link', { name: 'Visitor 1' }).click();
  await expect(page).toHaveURL(/\/inquiries\/\d+$/);
  const edit = `${new URL(page.url()).pathname}/edit`;
  await page.goto(edit);
  return edit;
}

/** Saves the open form with `text` for the time, as a line of text, so that the server alone judges it. */
async function savedAs(page: Page, text: string): Promise<void> {
  const control = page.getByLabel('Call at');
  await control.evaluate((element) => element.setAttribute('type', 'text'));
  await control.fill(text);
  await page.getByRole('button', { name: 'Save inquiry' }).click();
}

test('a time is posted, shown and opened again as it was typed', async ({ page }) => {
  const tag = await asked(page, ['14:05']);
  const edit = await editing(page, tag);
  const control = page.getByLabel('Call at');
  await expect(control).toHaveAttribute('type', 'time');
  await expect(control).toHaveValue('14:05');
  await control.fill('08:00');
  const posting = page.waitForRequest((request) => request.method() === 'POST');
  await page.getByRole('button', { name: 'Save inquiry' }).click();
  expect(new URLSearchParams((await posting).postData() ?? '').get('call_at')).toBe('08:00');
  await expect(page.locator('[data-field="call_at"]')).toHaveText('08:00');

  await page.goto(edit);
  await page.getByLabel('Call at').fill('');
  await page.getByRole('button', { name: 'Save inquiry' }).click();
  await expect(page).toHaveURL(/\/inquiries\/\d+$/);
  await page.goto(edit);
  await expect(page.getByLabel('Call at')).toHaveValue('');
});

test('the server refuses what is no time once, and what the check refuses', async ({ page }) => {
  const tag = await asked(page, ['14:05']);
  const edit = await editing(page, tag);
  const error = page.locator('#field-call_at-error');
  for (const text of ['0759', '0930', '9:30', '24:00', '09:30:15', '2026-01-01T09:30', 'noon']) {
    await savedAs(page, text);
    await expect(error).toHaveText(NO_TIME);
    await page.goto(edit);
    await expect(page.getByLabel('Call at')).toHaveValue('14:05');
  }
  for (const text of ['07:59', '18:01']) {
    await savedAs(page, text);
    await expect(error).toHaveText('The call at is outside 08:00 to 18:00, when the desk calls back.');
    await page.goto(edit);
    await expect(page.getByLabel('Call at')).toHaveValue('14:05');
  }
});

test('a list is narrowed to a range of times, its ends among them, and ordered by the clock', async ({ page }) => {
  const tag = await asked(page, ['12:00', '09:00', '', '08:59', '12:01']);
  await page.goto(`/inquiries?search=${tag}`);
  await page.getByLabel('Call at from').fill('09:00');
  await page.getByLabel('Call at to').fill('12:00');
  const names = page.locator('tbody tr td:first-child');
  await expect(names).toHaveCount(2);
  await page.getByRole('link', { name: 'Call at' }).click();
  await expect(names).toHaveText(['Visitor 2', 'Visitor 1']);
  await expect(page.getByLabel('Call at from')).toHaveValue('09:00');
  await expect(page.getByLabel('Call at to')).toHaveValue('12:00');
});

test('a stale save names a time that changed, and no time that did not', async ({ page, context }) => {
  const tag = await asked(page, ['14:05']);
  const edit = await editing(page, tag);
  const second = await context.newPage();
  await second.goto(edit);
  await second.getByLabel('Name').fill('Visitor 9');
  await second.getByRole('button', { name: 'Save inquiry' }).click();
  await expect(second).toHaveURL(/\/inquiries\/\d+$/);
  expectAnswer(edit, 409);
  await page.getByRole('button', { name: 'Save inquiry' }).click();
  await expect(page.locator('[data-slot="stale"]')).toContainText('Changed: Name.');

  await second.goto(edit);
  await second.getByLabel('Call at').fill('15:00');
  await second.getByRole('button', { name: 'Save inquiry' }).click();
  await expect(second).toHaveURL(/\/inquiries\/\d+$/);
  expectAnswer(edit, 409);
  await page.getByRole('button', { name: 'Save inquiry' }).click();
  await expect(page.locator('[data-slot="stale"]')).toContainText('Changed: Call at.');
  await expect(page.getByLabel('Call at')).toHaveValue('15:00');
});

test.describe('with no script', () => {
  test.use({ javaScriptEnabled: false, timezoneId: 'Asia/Tokyo' });

  test('a time is typed, kept and shown the same, in another zone', async ({ page }) => {
    const tag = await asked(page, ['17:30']);
    await editing(page, tag);
    await expect(page.getByLabel('Call at')).toHaveValue('17:30');
    await page.getByLabel('Call at').fill('07:00');
    await page.getByRole('button', { name: 'Save inquiry' }).click();
    await expect(page.locator('#field-call_at-error')).toContainText('outside 08:00 to 18:00');
    await expect(page.getByLabel('Call at')).toHaveValue('07:00');
    await page.getByLabel('Call at').fill('09:15');
    await page.getByRole('button', { name: 'Save inquiry' }).click();
    await expect(page.locator('[data-field="call_at"]')).toHaveText('09:15');
  });
});
