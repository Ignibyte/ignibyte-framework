/**
 * The requests of one session run one at a time: the shell's `one_at_a_time` takes the cache
 * lock `session:<id>` before the session is read. Here the lock is taken from outside, in the
 * database the cache keeps its locks in, as a request still running would hold it.
 */

import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { createUser, signIn } from '../account';
import { expect, test } from '../guard';
import { repository } from '../trial';

/** The cache's prefix, from the trial's `APP_NAME`; a wrong one fails the 423 below. */
const PREFIX = 'ignibyte_trial_cache_';

/** Runs `sql` on the suite's database, and returns what it printed. */
function sql(text: string): string {
  const ran = spawnSync('bash', [path.join(repository, 'bin', 'db.sh'), 'psql', '-d', 'ignibyte_trial_gate', '-tAc', text], {
    encoding: 'utf8',
  });
  expect(ran.status, ran.stderr).toBe(0);
  return ran.stdout.trim();
}

test.describe.configure({ timeout: 60_000 });

test('a request waits while another of its session runs, and no other request does', async ({ page, browser }) => {
  const held = createUser('Hollis');
  await signIn(page, held);
  const id = sql(`SELECT s.id FROM sessions s JOIN users u ON u.id = s.user_id WHERE u.email = '${held.email}'`);
  expect(id).toMatch(/^[A-Za-z0-9]{40}$/);
  const key = `${PREFIX}session:${id}`;
  sql(`INSERT INTO cache_locks (key, owner, expiration) VALUES ('${key}', 'outside', (now() at time zone 'utc') + interval '30 seconds')`);

  const other = await browser.newPage();
  await signIn(other, createUser('Odile'));
  const free = Date.now();
  expect((await other.request.get('/account')).status()).toBe(200);
  expect(Date.now() - free).toBeLessThan(5_000);

  const waited = Date.now();
  const blocked = await page.request.get('/account', { maxRedirects: 0 });
  expect(blocked.status()).toBe(423);
  expect(Date.now() - waited).toBeGreaterThan(9_000);

  sql(`DELETE FROM cache_locks WHERE key = '${key}'`);
  expect((await page.request.get('/account')).status()).toBe(200);
  expect(sql(`SELECT count(*) FROM cache_locks WHERE key = '${key}'`)).toBe('0');
  await other.close();
});
