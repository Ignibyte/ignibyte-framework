/**
 * A job on a schedule is put on the queue once for a moment, however often it is asked:
 * its claim in `job_runs` and its job in `jobs` are tied by the trigger `job_runs_once`,
 * which reads the schedule's own mark alone. What a lost reply leaves behind is planted
 * here, as the database would hold it; a job the app dispatches has no mark.
 */

import { spawn, spawnSync } from 'node:child_process';
import path from 'node:path';

import { createUser, signIn } from '../account';
import { expect, test } from '../guard';
import { binary, environment, repository, trial } from '../trial';

/** What an INSERT gives to `jobs` beside the payload. */
const COLUMNS = 'queue, payload, attempts, available_at, created_at';

/** Runs `text` on the suite's database, and returns what it printed. */
function sql(text: string): string {
  const ran = spawnSync('bash', [path.join(repository, 'bin', 'db.sh'), 'psql', '-d', 'ignibyte_trial_gate', '-qtAc', text], {
    encoding: 'utf8',
  });
  expect(ran.status, ran.stderr).toBe(0);
  return ran.stdout.trim();
}

/** Asks for `send_reminders` at `moment`, and returns how it exited and what it said. */
function ask(moment: string): Promise<{ status: number | null; output: string }> {
  return new Promise((resolve, reject) => {
    const run = spawn(binary, ['jobs:run', 'send_reminders', '--for', moment], {
      cwd: trial,
      env: { ...process.env, ...environment(), QUEUE_CONNECTION: 'database' },
    });
    let output = '';
    const keep = (text: Buffer) => (output += text.toString());
    run.stdout.on('data', keep);
    run.stderr.on('data', keep);
    run.on('error', reject);
    run.on('close', (status) => resolve({ status, output }));
  });
}

/** Asks for the job at `moment`, and holds that it was queued now, or that it was already. */
async function asked(moment: string, is: 'now' | 'already'): Promise<void> {
  const { status, output } = await ask(moment);
  expect(status, output).toBe(0);
  expect(output).toContain(is === 'now' ? `for ${moment}.` : `was queued for ${moment} already`);
}

/** The jobs in `jobs` for `moment`, as a condition. */
const jobsOf = (moment: string) => `payload::json->>'job' = 'send_reminders' AND payload::json->'data'->>'moment' = '${moment}'`;

/** How many claims and jobs there are for `moment`. */
function counted(moment: string): string {
  return sql(`SELECT (SELECT count(*) FROM job_runs WHERE job = 'send_reminders' AND moment = '${moment}'),
    (SELECT count(*) FROM jobs WHERE ${jobsOf(moment)})`);
}

/** The moments of this file, long before any task of the suite is due. */
const day = (nth: number) => `2001-02-0${nth}T07:00:00Z`;

test.afterAll(() => {
  sql("DELETE FROM jobs WHERE payload::json->'data'->>'moment' LIKE '2001-02-%'");
});

test('a moment asked again, or by many at once, has one claim and one job', async () => {
  await asked(day(1), 'now');
  await asked(day(1), 'already');
  expect(counted(day(1))).toBe('1|1');

  const all = await Promise.all(Array.from({ length: 8 }, () => ask(day(2))));
  expect(all.map(({ status }) => status)).toEqual(Array.from({ length: 8 }, () => 0));
  expect(all.filter(({ output }) => output.includes('Queued')).length).toBe(1);
  expect(counted(day(2))).toBe('1|1');
});

test('a claim whose job was never queued is asked again, and one from before counts as queued', async () => {
  const claim = (moment: string, columns = '', values = '') =>
    sql(`INSERT INTO job_runs (job, moment, created_at, updated_at${columns}) VALUES ('send_reminders', '${moment}', now(), now()${values})`);
  claim(day(3), ', queued_id', ', NULL');
  await asked(day(3), 'now');
  expect(counted(day(3))).toBe('1|1');

  claim(day(4));
  await asked(day(4), 'already');
  expect(counted(day(4))).toBe('1|0');
});

test('the insert of a scheduled job sent twice queues it once, and any other job is queued', async () => {
  await asked(day(5), 'now');
  const payload = sql(`SELECT payload FROM jobs WHERE ${jobsOf(day(5))}`);
  expect(JSON.parse(payload)).toHaveProperty('deduplication_id', expect.stringMatching(/^ignibyte:job-run:\d+$/));
  const insert = (text: string) => sql(`INSERT INTO jobs (${COLUMNS}) VALUES ('default', $p$${text}$p$, 0, now(), now())`);
  insert(payload);
  expect(counted(day(5))).toBe('1|1');
  // A worker may have taken the first before the second arrives.
  sql(`DELETE FROM jobs WHERE ${jobsOf(day(5))}`);
  insert(payload);
  expect(counted(day(5))).toBe('1|0');

  // As `queue:retry` sends it, and as the app's own code would: with no mark.
  const { deduplication_id: _mark, ...unmarked } = JSON.parse(payload) as Record<string, unknown>;
  insert(JSON.stringify(unmarked));
  insert(JSON.stringify({ ...unmarked, id: '01a29fbd-dc4c-78bc-989d-ba26918fb312' }));
  expect(counted(day(5))).toBe('1|2');
  // Nor is a job of the app's that only speaks of the mark.
  insert(JSON.stringify({ ...unmarked, note: { deduplication_id: 'ignibyte:job-run:1' } }));
  expect(counted(day(5))).toBe('1|3');
});

test('a notice whose job is run twice is kept once', async ({ page }) => {
  const work = (...args: string[]) => {
    const ran = spawnSync(binary, ['queue:work', '--stop-when-empty', ...args], {
      cwd: trial,
      env: { ...process.env, ...environment(), MAIL_MAILER: 'log', QUEUE_CONNECTION: 'database' },
      encoding: 'utf8',
    });
    expect(ran.status, ran.stderr).toBe(0);
  };
  const user = createUser('Nora');
  await signIn(page, user);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Long due');
  await page.getByLabel('Due').fill('2001-02-06');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
  // What a delivery carries is encrypted, so its job is known by its channel. The queue is
  // emptied first, and no other user has a task due by that day.
  const notice = "payload::json->>'job' = 'app'";
  work();
  await asked(day(6), 'now');
  // Another test's job may come due at any time and be taken first.
  const notices = () => sql(`SELECT count(*) FROM jobs WHERE ${notice}`);
  for (let tries = 0; tries < 10 && notices() === '0'; tries += 1) {
    work('--max-jobs=1');
  }
  expect(notices()).toBe('1');

  // As a worker leaves it that dies once the notice is kept, and before its job is deleted.
  const payload = sql(`SELECT payload FROM jobs WHERE ${notice}`);
  sql(`INSERT INTO jobs (${COLUMNS}) VALUES ('default', $p$${payload}$p$, 0, now(), now())`);
  work();
  const kept = `FROM inbox_items JOIN users ON users.id = user_id WHERE email = '${user.email}'`;
  expect(sql(`SELECT count(*), count(key) ${kept}`)).toBe('1|1');
  sql(`DELETE FROM tasks WHERE owner_id = (SELECT id FROM users WHERE email = '${user.email}')`);
});
