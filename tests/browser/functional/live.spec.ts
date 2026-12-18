/**
 * A live part, `YourTasks`, over the tasks: a task written anywhere asks the
 * page for the part again, with no reload. Its stream ends when its reader may
 * no longer see it, and a page drawn with no script opens none.
 */

import { spawnSync } from 'node:child_process';

import { createUser, signIn, signOut, type User } from '../account';
import { expect, test, type BrowserContext, type Page, type Request } from '../guard';
import { environment } from '../trial';

/** The part on a page. */
const part = (page: Page) => page.locator('[data-region="aside"] ul');

/** Whether `request` opens a page's stream. */
const isStream = (request: Request) => request.headers()['tessera-request'] === 'stream';

/** Adds a task to do of the signed-in user's, on `page`. */
async function addTask(page: Page, title: string): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

/**
 * The streams a page opened and those that ended, by Chromium's own network
 * events: Playwright tells no end of a body read as it streams.
 */
class Streams {
  /** The id of each stream request, as Chromium names it. */
  readonly opened = new Set<string>();
  /** Those of them whose body has ended, or failed. */
  readonly ended = new Set<string>();

  /** Starts counting the streams of `page`. */
  static async of(page: Page): Promise<Streams> {
    const streams = new Streams();
    const session = await page.context().newCDPSession(page);
    await session.send('Network.enable');
    session.on('Network.requestWillBeSent', (event) => {
      const headers = Object.entries(event.request.headers);
      if (headers.some(([name, value]) => name.toLowerCase() === 'tessera-request' && value === 'stream')) {
        streams.opened.add(event.requestId);
      }
    });
    const end = (event: { requestId: string }) => {
      if (streams.opened.has(event.requestId)) {
        streams.ended.add(event.requestId);
      }
    };
    session.on('Network.loadingFinished', end);
    session.on('Network.loadingFailed', end);
    return streams;
  }

  /** How many are open. */
  get open(): number {
    return this.opened.size - this.ended.size;
  }
}

/** An editor watching `/reports`, and the streams of the page. */
interface Watching {
  user: User;
  streams: Streams;
}

/** Signs an editor in on `page` with one task, opens `/reports`, and marks its window. */
async function watching(page: Page): Promise<Watching> {
  const user = createUser('Lena', 'editor');
  await signIn(page, user);
  await addTask(page, 'Order salt');
  const streams = await Streams.of(page);
  const opened = page.waitForResponse((response) => isStream(response.request()));
  await page.goto('/reports');
  await expect(part(page).getByRole('link')).toHaveText(['Order salt']);
  const stream = await opened;
  expect(stream.headers()['content-type']).toBe('text/event-stream');
  await expect.poll(() => streams.open).toBe(1);
  await page.evaluate(() => Object.assign(window, { kept: true }));
  return { user, streams };
}

/** Runs `sql` on the suite's database. */
function sql(statement: string): void {
  const run = spawnSync('psql', ['-q', '-v', 'ON_ERROR_STOP=1', '-c', statement, environment().DATABASE_URL], {
    encoding: 'utf8',
  });
  if (run.status !== 0) {
    throw new Error(`psql exited ${run.status}: ${run.stderr}`);
  }
}

test('a task written in another tab is shown with no reload', async ({ page, context }) => {
  await watching(page);
  const tab = await context.newPage();
  await addTask(tab, 'Mend the gate');
  await tab.close();
  await expect(part(page).getByRole('link')).toHaveText(['Order salt', 'Mend the gate'], { timeout: 3_000 });
  expect(await page.evaluate(() => 'kept' in window)).toBe(true);
});

/** Holds that the stream of `page` ends within `within` ms, and that none is answered again. */
async function ended(page: Page, streams: Streams, within: number): Promise<void> {
  await expect.poll(() => streams.open, { timeout: within, intervals: [100] }).toBe(0);
  const answered: string[] = [];
  page.on('response', (response) => {
    if (isStream(response.request()) && response.headers()['content-type'] === 'text/event-stream') {
      answered.push(response.url());
    }
  });
  await page.waitForTimeout(3_000);
  expect(answered, 'a stream was answered again').toEqual([]);
}

test('a stream ends within two seconds of its reader losing the role', async ({ page }) => {
  const { user, streams } = await watching(page);
  const ends = ended(page, streams, 2_500);
  sql(`update users set role = null where email = '${user.email}'`);
  await ends;
});

test('a stream ends within a minute of its reader signing out', async ({ page, context }) => {
  test.setTimeout(100_000);
  const { streams } = await watching(page);
  const ends = ended(page, streams, 65_000);
  const tab = await context.newPage();
  await tab.goto('/account');
  await signOut(tab);
  await ends;
});

test('a page with no script draws the part and opens no stream', async ({ browser }) => {
  const context: BrowserContext = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  let streams = 0;
  page.on('request', (request) => {
    streams += isStream(request) ? 1 : 0;
  });
  await signIn(page, createUser('Lena', 'editor'));
  await addTask(page, 'Order salt');
  await page.goto('/reports');
  await page.getByRole('link', { name: 'Show: Your tasks' }).click();
  await expect(part(page).getByRole('link')).toHaveText(['Order salt']);
  await page.waitForTimeout(1_500);
  expect(streams).toBe(0);
  await context.close();
});
