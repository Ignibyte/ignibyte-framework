/**
 * Two writes that overlap: a role that changes while a write is under way, a row that is given away, and two that add one email. The write asks who writes again once it
 * holds its row, so what is stored is what one order of the two would leave. Each write
 * is stopped where it waits for a row that a second connection holds.
 */

import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { createUser, signIn } from '../account';
import { expect, expectAnswer, test, type Page } from '../guard';
import { binary, environment, repository, trial } from '../trial';

/** The database the browser lane empties and migrates before each run. */
const DATABASE = 'ignibyte_trial_gate';

/** What `bash` runs for `psql` on it. */
const PSQL = [path.join(repository, 'bin', 'db.sh'), 'psql', '-X', '-qAt', '-v', 'ON_ERROR_STOP=1', '-d', DATABASE];

/** The longest a step of the second connection may take, in milliseconds. */
const STEP = 10_000;

/**
 * The longest PostgreSQL leaves a held transaction idle, in seconds. It ends one that this
 * process could not, and a test that took longer fails, for its commit does.
 */
const IDLE = 20;

/** Runs `text` on the suite's database, and returns what it printed. */
function sql(text: string): string {
  const ran = spawnSync('bash', [...PSQL, '-c', text], { encoding: 'utf8', timeout: STEP });
  expect(ran.status, ran.stderr).toBe(0);
  return ran.stdout.trim();
}

/** What `work` comes to, or an error that names `what` when it takes longer than a step may. */
async function within<T>(work: Promise<T>, what: string): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${what} took longer than ${STEP} ms`)), STEP);
  });
  try {
    return await Promise.race([work, late]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Runs `text` in a transaction of a second connection, and `during` while it is held.
 * `during` is given what commits it, which fails unless `psql` then ends with 0. However
 * `during` ends, the transaction is over and its connection closed before this returns.
 */
async function whileHeld(text: string, during: (letGo: () => Promise<void>) => Promise<void>): Promise<void> {
  const psql = spawn('bash', PSQL, { stdio: ['pipe', 'pipe', 'inherit'] });
  // A write to a connection that is gone is told by how it ended.
  psql.stdin.on('error', () => undefined);
  const ended = new Promise<number | null>((resolve) => {
    psql.on('close', (code) => resolve(code));
  });
  const held = new Promise<void>((resolve, reject) => {
    createInterface({ input: psql.stdout }).on('line', (line) => {
      if (line === 'held') {
        resolve();
      }
    });
    void ended.then((code) => reject(new Error(`the second connection ended with ${code} and held nothing`)));
  });
  let isLetGo = false;
  try {
    psql.stdin.write(`SET lock_timeout = '${STEP}ms';\nSET idle_in_transaction_session_timeout = '${IDLE}s';\n`);
    psql.stdin.write(`BEGIN;\n${text};\n\\echo held\n`);
    await within(held, 'the second connection');
    await during(async () => {
      isLetGo = true;
      psql.stdin.end('COMMIT;\n');
      expect(await within(ended, 'the commit'), 'how the commit ended').toBe(0);
    });
    expect(isLetGo, 'what was held is let go by the test').toBe(true);
  } finally {
    if (!isLetGo) {
      psql.stdin.end('ROLLBACK;\n');
    }
    // The process is this test's own child. One that does not end is killed, and
    // PostgreSQL then ends its transaction by the limit set above.
    await within(ended, 'the end of the second connection').catch((late: unknown) => {
      psql.kill('SIGKILL');
      throw late;
    });
  }
}

/** Waits until `count` of the app's connections wait for a lock. */
async function waiting(count: number): Promise<void> {
  const asked = `SELECT count(*) FROM pg_stat_activity WHERE datname = '${DATABASE}' AND wait_event_type = 'Lock'`;
  await expect.poll(() => Number(sql(asked)), { timeout: STEP }).toBeGreaterThanOrEqual(count);
}

test.describe.configure({ timeout: 60_000 });

/** Makes an announcement titled `title` as the admin of `page`, and returns its id. */
async function announce(page: Page, title: string): Promise<string> {
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill(title);
  await page.locator('[data-slot="form-view"] button[type="submit"], [data-slot="form-view"] .btn-primary').first().click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
  return new URL(page.url()).pathname.split('/').at(-1) ?? '';
}

/** The id of the user whose email is `email`. */
const idOf = (email: string) => sql(`SELECT id FROM users WHERE email = '${email}'`);

test('an edit is refused when its writer was turned off before it was written', async ({ page, browser }) => {
  await signIn(page, createUser('Ada', 'admin'));
  const id = await announce(page, 'As it was');
  const ed = createUser('Ed', 'editor');
  const theirs = await (await browser.newContext()).newPage();
  await signIn(theirs, ed);
  await theirs.goto(`/announcements/${id}/edit`);
  await theirs.getByLabel('Title').fill('Too late');
  const row = `SELECT md5(a::text) FROM announcements a WHERE id = ${id}`;
  const before = sql(row);

  const answer = theirs.waitForResponse((one) => one.request().method() === 'POST');
  await whileHeld(`SELECT id FROM announcements WHERE id = ${id} FOR UPDATE`, async (letGo) => {
    expectAnswer(`/announcements/${id}/edit`, 403);
    await theirs.getByRole('button', { name: 'Save' }).click({ noWaitAfter: true });
    await waiting(1);
    // The whole of what the members page does to them, while the edit waits.
    await page.goto(`/staff/${idOf(ed.email)}`);
    await page.getByRole('button', { name: 'Turn off' }).click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click();
    await expect(page.getByRole('button', { name: 'Turn on and invite again' })).toBeVisible();
    await letGo();
  });
  expect((await answer).status()).toBe(403);
  expect(sql(row)).toBe(before);
  await theirs.context().close();
});

test('an edit that asked first is written, and the change of its writer waits for it', async ({ page, browser }) => {
  await signIn(page, createUser('Ada', 'admin'));
  const id = await announce(page, 'As it was');
  const [ed, mina] = [createUser('Ed', 'editor'), createUser('Mina', 'editor')];
  const theirs = await (await browser.newContext()).newPage();
  await signIn(theirs, ed);
  await theirs.goto(`/announcements/${id}/edit`);
  await theirs.getByLabel('Title').fill('In time');
  await theirs.getByLabel('Written by').selectOption(idOf(mina.email));

  // The row names Mina, whom the second connection holds: the edit waits as it writes.
  await whileHeld(`SELECT id FROM users WHERE id = ${idOf(mina.email)} FOR UPDATE`, async (letGo) => {
    await theirs.getByRole('button', { name: 'Save' }).click({ noWaitAfter: true });
    await waiting(1);
    await page.goto(`/staff/${idOf(ed.email)}`);
    await page.getByRole('button', { name: 'Turn off' }).click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Turn off' }).click({ noWaitAfter: true });
    await waiting(2);
    await letGo();
  });
  await expect(page.getByRole('button', { name: 'Turn on and invite again' })).toBeVisible();
  expect(sql(`SELECT title FROM announcements WHERE id = ${id}`)).toBe('In time');
  await theirs.goto('/account');
  await expect(theirs).toHaveURL(/\/sign-in$/);
  await theirs.context().close();
});

test('an admin whose role was taken first adds no one, and mails nothing', async ({ page }) => {
  const [vera, late] = [createUser('Vera', 'admin'), `late-${Date.now()}@example.com`];
  await signIn(page, vera);
  await page.goto('/staff');
  const form = page.locator('[data-slot="form-view"]');
  await form.getByLabel('Name').fill('Late');
  await form.getByLabel('Email').fill(late);
  await form.getByLabel('Role').selectOption({ label: 'Editor' });
  const jobs = sql('SELECT count(*) FROM jobs');

  const answer = page.waitForResponse((one) => one.request().method() === 'POST');
  await whileHeld(`UPDATE users SET role = 'editor' WHERE id = ${idOf(vera.email)}`, async (letGo) => {
    expectAnswer('/staff', 403);
    await form.getByRole('button', { name: 'Add' }).click({ noWaitAfter: true });
    await waiting(1);
    await letGo();
  });
  expect((await answer).status()).toBe(403);
  expect(sql(`SELECT count(*) FROM users WHERE email = '${late}'`)).toBe('0');
  expect(sql('SELECT count(*) FROM jobs')).toBe(jobs);
});

/** How a command ended: its status, and what it printed. */
interface Ended {
  status: number | null;
  said: string;
}

/**
 * Runs `user:create` for `email`, and `during` once it has begun. However this returns, the
 * command is over: one that is still running then is killed, and its end waited for. What
 * it had not committed is taken back by PostgreSQL.
 */
async function adding(email: string, during: () => Promise<void> = async () => undefined): Promise<Ended> {
  const command = spawn(binary, ['user:create', email, '--name', 'Second', '--role', 'editor'], {
    cwd: trial,
    env: { ...process.env, ...environment() },
  });
  let said = '';
  for (const stream of [command.stdout, command.stderr]) {
    stream.setEncoding('utf8').on('data', (text: string) => (said += text));
  }
  // A write to a command that is gone is told by how it ended.
  command.stdin.on('error', () => undefined);
  const ended = new Promise<Ended>((resolve, reject) => {
    command.on('error', reject);
    command.on('close', (status) => resolve({ status, said }));
  });
  const over = ended.then(
    () => undefined,
    () => undefined,
  );
  try {
    command.stdin.end(`${randomBytes(12).toString('hex')}\n`);
    await during();
    return await within(ended, 'user:create');
  } finally {
    // The process is this test's own child.
    if (command.exitCode === null && command.signalCode === null) {
      command.kill('SIGKILL');
    }
    await within(over, 'the end of user:create');
  }
}

test('a write of a row that was given away while it waited is refused, and the row is as its new owner has it', async ({ page }) => {
  await signIn(page, createUser('Ada'));
  const ben = createUser('Ben');
  for (const how of ['Save note', 'Delete']) {
    await page.goto('/notes/create');
    await page.getByLabel('Title').fill('As it was');
    await page.getByLabel('Body').fill('As it was');
    await page.getByRole('button', { name: 'Create note' }).click();
    await expect(page).toHaveURL(/\/notes\/\d+$/);
    const note = new URL(page.url()).pathname;
    const id = note.split('/').at(-1) ?? '';
    const row = `SELECT owner_id, title FROM notes WHERE id = ${id}`;
    const address = how === 'Delete' ? note : `${note}/edit`;
    if (how !== 'Delete') {
      await page.goto(address);
      await page.getByLabel('Title').fill('Too late');
    }

    const answer = page.waitForResponse((one) => one.request().method() === 'POST');
    await whileHeld(`UPDATE notes SET owner_id = ${idOf(ben.email)} WHERE id = ${id}`, async (letGo) => {
      expectAnswer(address, 404);
      await page.getByRole('button', { name: how }).click({ noWaitAfter: true });
      await waiting(1);
      await letGo();
    });
    expect((await answer).status(), how).toBe(404);
    expect(sql(row), how).toBe(`${idOf(ben.email)}|As it was`);
  }
});

test('a command that adds an email another adds first says what it says of any account', async () => {
  const email = `zoe-${randomBytes(6).toString('hex')}@example.com`;
  const refused: Ended = { status: 1, said: `\`${email}\` already has an account.\n` };
  await whileHeld(
    `INSERT INTO users (name, email, password, created_at, updated_at) VALUES ('First', '${email}', '-', now(), now())`,
    async (letGo) => {
      const added = await adding(email, async () => {
        await waiting(1);
        await letGo();
      });
      expect(added).toEqual(refused);
    },
  );
  // The same words as of an account that was there before the command began.
  expect(await adding(email)).toEqual(refused);
  expect(sql(`SELECT count(*) || min(name) FROM users WHERE email = '${email}'`)).toBe('1First');
});
