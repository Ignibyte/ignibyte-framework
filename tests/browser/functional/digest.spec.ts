/**
 * The trial's parts with no page: the `digests:send` command, the `Digest`
 * service it is given, the `SendDigest` job it queues, and the `TaskDigest`
 * mail the worker sends, read from the log mailer's output. Each spec's
 * user is new, so another spec's tasks are never in their mail.
 */

import { spawnSync } from 'node:child_process';
import { createUser, signIn } from '../account';
import { expect, test } from '../guard';
import { binary, environment, trial } from '../trial';

/** Runs the trial's binary with `args`, and returns all it printed. */
function run(...args: string[]): string {
  const ran = spawnSync(binary, args, {
    cwd: trial,
    env: { ...process.env, ...environment(), MAIL_MAILER: 'log', QUEUE_CONNECTION: 'database' },
    encoding: 'utf8',
  });
  expect(ran.status, ran.stderr).toBe(0);
  return ran.stdout + ran.stderr;
}

test('a digest is queued by the command, and mailed by the worker to its user', async ({ page }) => {
  const user = createUser('Dora');
  await signIn(page, user);
  await page.goto('/tasks/create');
  const title = `Digest ${user.email}`;
  await page.getByLabel('Title').fill(title);
  await page.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByText(title)).toBeVisible();

  expect(run('digests:send')).toMatch(/Queued \d+ digests\./);
  const sent = run('queue:work', '--stop-when-empty');
  expect(sent).toContain(user.email);
  expect(sent).toContain(title);
});

test('a middleware on `web` stands around a page, and not around a static file', async ({ request }) => {
  const page = await request.get('/sign-in');
  expect(page.headers()['server-timing']).toMatch(/^app;dur=\d+$/);
  const file = await request.get('/favicon.ico');
  expect(file.status()).toBe(200);
  expect(file.headers()['server-timing']).toBeUndefined();
});

test('a task that is ticked done is not mailed, and a second run of the day mails nothing', async ({ page }) => {
  const user = createUser('Dora');
  await signIn(page, user);
  const open = `Open ${user.email}`;
  const ticked = `Ticked ${user.email}`;
  for (const title of [open, ticked]) {
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Done').setChecked(title === ticked);
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
  }
  run('digests:send');
  const sent = run('queue:work', '--stop-when-empty');
  expect(sent).toContain(open);
  expect(sent).not.toContain(ticked);

  run('digests:send');
  expect(run('queue:work', '--stop-when-empty')).not.toContain(user.email);
});
