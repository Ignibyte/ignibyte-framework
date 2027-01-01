/**
 * The kinds of page the recipes write, each with how to reach it. The
 * `audit` and `visual` projects both walk this list, so a kind cannot be
 * audited and not drawn.
 *
 * Each kind makes its own user, so it sees only the rows it made, whatever
 * ran before it. What a kind shows that changes from run to run (the user's
 * email) is in its `masked`.
 */

import { spawnSync } from 'node:child_process';
import { randomBytes, randomInt } from 'node:crypto';

import { choosePassword, createUser, linkMailedTo, person, signIn, signOut, submitSignIn } from './account';
import { expect, expectAnswer, gotoExpecting, type Locator, type Page } from './guard';
import { binary, environment, trial } from './trial';

/** One kind of page. */
export interface Kind {
  /** Its name: the test's, and the baseline's file. */
  name: string;
  /** The page it shows, as the surface names it. */
  shows: string;
  /** Brings `page` to the kind, as a new user where it needs one. */
  open: (page: Page) => Promise<void>;
  /** What on it changes from run to run. */
  masked?: (page: Page) => Locator[];
}

/** The modes a page is drawn in. */
export const SCHEMES = ['light', 'dark'] as const;

/** Signs a new user in. */
async function signedIn(page: Page): Promise<void> {
  await signIn(page, createUser('Vera'));
}

/** Creates the one note a kind shows, and lands on its page. */
async function note(page: Page): Promise<void> {
  await signedIn(page);
  await page.goto('/notes/create');
  await page.getByLabel('Title').fill('Groceries');
  await page.getByLabel('Body').fill('Milk, eggs\nand bread');
  await page.getByRole('button', { name: 'Create note' }).click();
  await expect(page).toHaveURL(/\/notes\/\d+$/);
}

/** The first day of the month `back` months before this one, in UTC, as a date input takes it. */
function monthsAgo(back: number): string {
  const now = new Date();
  return new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, 1)).toISOString().slice(0, 10);
}

/**
 * Signs a new user in, who adds a task with a budget for three of the last twelve months, and opens the dashboard
 * over a range of days fixed long before, which no row is in and no month changes.
 */
async function dashboard(page: Page): Promise<void> {
  await signedIn(page);
  for (const [title, budget, back] of [['Order salt', '40', 0], ['Mend the gate', '100', 2], ['Paint', '65', 7]] as const) {
    await page.goto('/tasks/create');
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Budget').fill(budget);
    await page.getByLabel('Due').fill(monthsAgo(back));
    if (back > 0) await page.getByLabel('Status').selectOption('done');
    await page.getByRole('button', { name: 'Create task' }).click();
    await expect(page).toHaveURL(/\/tasks\/\d+$/);
  }
  await page.goto('/dashboard?from=2026-01-01&to=2026-01-31');
  await expect(page.getByRole('heading', { level: 1, name: 'Dashboard' })).toBeVisible();
}

/** Creates the one task a kind shows, a value in every field, and lands on its page. */
async function task(page: Page): Promise<void> {
  await signedIn(page);
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill('Ship it');
  await page.getByLabel('Details').fill('Before the\nweekend');
  await page.getByLabel('Priority').fill('2');
  await page.getByLabel('Estimate').fill('90');
  await page.getByLabel('Budget').fill('12.50');
  await page.getByLabel('Done').check();
  await page.getByLabel('Due').fill('2027-01-15');
  await page.getByLabel('Status').selectOption('doing');
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

/** A PNG of four pixels by three, in two blues. */
const PICTURE = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAQAAAADCAIAAAA7ljmRAAAAGElEQVR4nGOImvZMLuoEhGSAs4AkA7IMAGPCEoWgi/e7AAAAAElFTkSuQmCC',
  'base64',
);

/** A PDF with nothing on its page. */
const PAPER = Buffer.from('%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[]/Count 0>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n');

/** Adds `buffer`, named `name`, to the attachments of the task whose page is open. */
async function attach(page: Page, name: string, mimeType: string, buffer: Buffer): Promise<void> {
  const before = await page.locator('[data-field="attachments"] li').count();
  await page.getByLabel('A file to add to Attachments').setInputFiles({ name, mimeType, buffer });
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.locator('[data-field="attachments"] li')).toHaveCount(before + 1);
}

/**
 * Posts the one announcement a kind shows, as an admin, and lands on its page.
 * Its rows are everybody's, so a list finds it by the tag in its body.
 */
async function announcement(page: Page, body = 'Bring\nboots'): Promise<void> {
  await signIn(page, createUser('Vera', 'admin'));
  await page.goto('/announcements/create');
  await page.getByLabel('Title').fill('The yard floods');
  await page.getByLabel('Body').fill(body);
  await page.getByLabel('Urgent').check();
  await page.getByRole('button', { name: 'Create announcement' }).click();
  await expect(page).toHaveURL(/\/announcements\/\d+$/);
}

/** Opens `path`, a list of the announcements, with the one posted for it alone. */
async function announced(page: Page, path: string, reader?: string): Promise<void> {
  const tag = randomBytes(6).toString('hex');
  await announcement(page, tag);
  if (reader !== undefined) {
    await page.context().clearCookies();
    await signIn(page, createUser(reader));
  }
  await page.goto(`${path}?search=${tag}`);
  await expect(page.getByText('The yard floods')).toBeVisible();
}

/**
 * Has a visitor ask about a notice, with a tag of its own in the question, then opens the
 * inquiries as an admin, searched for that tag, so the list holds it alone. The list shows
 * no question, so the tag moves none of its columns.
 */
async function inquired(page: Page): Promise<void> {
  const tag = randomBytes(6).toString('hex');
  await announcement(page);
  const notice = new URL(page.url()).pathname.replace('/announcements/', '/notices/');
  await page.context().clearCookies();
  await page.goto(notice);
  await page.getByRole('link', { name: 'Ask about it' }).click();
  await page.getByLabel('Name').fill('Ida Wells');
  await page.getByLabel('Email').fill('ida@example.test');
  await page.getByLabel('Question').fill(`Is the yard open on Sunday? ${tag}`);
  await page.getByLabel('Call at').fill('09:30');
  await page.getByRole('button', { name: 'Ask about it' }).click();
  await expect(page).toHaveURL(notice);
  await signIn(page, createUser('Vera', 'admin'));
  await page.goto(`/inquiries?search=${tag}`);
  await expect(page.getByText('Ida Wells')).toBeVisible();
}

/** Opens the inquiry a visitor asked, as an admin. */
async function inquiry(page: Page): Promise<void> {
  await inquired(page);
  await page.getByRole('link', { name: 'Ida Wells' }).click();
  await expect(page).toHaveURL(/\/inquiries\/\d+$/);
}

/** The search's input, which holds the tag. */
const searched = (page: Page) => [page.getByRole('searchbox')];

/**
 * Has an admin invite a new person, signs the admin out, and returns the link the
 * person was mailed.
 */
async function invited(page: Page): Promise<string> {
  const grace = person('Grace');
  await signIn(page, createUser('Vera', 'admin'));
  await page.goto('/staff');
  const form = page.locator('[data-slot="form-view"]');
  await form.getByLabel('Name').fill(grace.name);
  await form.getByLabel('Email').fill(grace.email);
  await form.getByLabel('Role').selectOption({ label: 'Editor' });
  await form.getByRole('button', { name: 'Add' }).click();
  await expect(page.getByRole('status').filter({ hasText: `${grace.name} is invited.` })).toBeVisible();
  // Other workers add members all the while, so the new one is found by their address.
  await page.goto(`/staff?search=${encodeURIComponent(grace.email)}`);
  await expect(page.getByRole('cell', { name: grace.email })).toBeVisible();
  await signOut(page);
  return linkMailedTo(grace.email);
}

/**
 * Logs a parcel, and lands on its page. The database numbers it after every
 * parcel of the run, so `numbered` then writes a fixed number in its place.
 */
async function parcel(page: Page): Promise<void> {
  await signedIn(page);
  await page.goto('/parcels/create');
  await page.getByLabel('Barcode').fill('1236');
  await page.getByLabel('Email').fill('Ada@Example.com');
  await page.getByLabel('Year').fill('2020');
  await page.getByLabel('Weight').fill('1.5');
  await page.getByRole('button', { name: 'Create parcel' }).click();
  await expect(page).toHaveURL(/\/parcels\/\d+$/);
}

/** Writes the first number of each counter over the one the page shows. */
async function numbered(page: Page): Promise<void> {
  await page.getByText(/^P-\d{5,}$/).evaluate((one) => void (one.textContent = 'P-00001'));
  await page.getByText(/^1\d{3}$/).filter({ hasNotText: '1236' }).evaluate((one) => void (one.textContent = '1000'));
}

/** Creates the one book a kind shows, through the module's crud, and lands on its page. */
async function book(page: Page): Promise<void> {
  await signedIn(page);
  await page.goto('/books/create');
  await page.getByLabel('Title').fill('Emma');
  await page.getByLabel('Author').fill('Jane Austen');
  await page.getByLabel('Status').selectOption('reading');
  await page.getByRole('button', { name: 'Create book' }).click();
  await expect(page).toHaveURL(/\/books\/\d+$/);
}

/** Lends the one book, with both moments, through the form, and lands on the loan's page. */
async function loan(page: Page): Promise<void> {
  await book(page);
  await page.goto('/loans/create');
  await page.getByLabel('Borrower').fill('Grace');
  await page.getByLabel('Book').fill('Emma');
  await page.getByLabel('Due at').fill('2027-01-15T09:30');
  await page.getByLabel('Returned at').fill('2027-01-12T18:05');
  await page.getByRole('button', { name: 'Create loan' }).click();
  await expect(page).toHaveURL(/\/loans\/\d+$/);
}

/** Creates a task through the form, and lands on its page. */
async function taskDue(page: Page, title: string, due: string, status: string): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Due').fill(due);
  await page.getByLabel('Status').selectOption(status);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

/** Runs the trial's command `args`, and fails with what it said when it fails. */
function command(args: string[]): string {
  const run = spawnSync(binary, args, { cwd: trial, env: { ...process.env, ...environment() }, encoding: 'utf8' });
  if (run.status !== 0) {
    throw new Error(`${args.join(' ')} exited ${run.status}: ${run.stdout}${run.stderr}`);
  }
  return run.stdout;
}

/**
 * Signs a new user in with a task long overdue, has the reminders run for a day
 * no other run took (a run is queued once for a day), and opens the inbox, which
 * holds the one notice.
 */
async function reminded(page: Page): Promise<void> {
  await signedIn(page);
  await taskDue(page, 'Renew the lease', '2000-01-01', 'todo');
  const day = new Date(Date.UTC(2000, 0, 2) + randomInt(0, 7300) * 86_400_000);
  command(['jobs:run', 'send_reminders', '--for', day.toISOString().replace(/\.\d+Z$/, 'Z')]);
  command(['queue:work', '--stop-when-empty']);
  await page.goto('/inbox');
  await expect(page.locator('[data-slot="inbox-list"] li')).toHaveCount(1);
}

export const KINDS: readonly Kind[] = [
  { name: 'home', shows: 'welcome', open: async (page) => void (await page.goto('/')) },
  { name: 'not-found', shows: 'error', open: async (page) => void (await gotoExpecting(page, '/no-such-page', 404)) },
  { name: 'sign-in', shows: 'sign-in', open: async (page) => void (await page.goto('/sign-in')) },
  {
    name: 'sign-in-refused',
    shows: 'sign-in',
    open: async (page) => {
      await submitSignIn(page, 'nobody@example.com', 'not-a-password');
      await expect(page.locator('[data-error-summary]')).toBeFocused();
    },
  },
  {
    name: 'account',
    shows: 'account',
    open: async (page) => {
      await signIn(page, createUser('Vera'));
      await expect(page.getByRole('heading', { level: 1, name: 'Account' })).toBeVisible();
    },
    masked: (page) => [page.getByRole('main').getByText(/@example\.com$/)],
  },
  {
    name: 'page',
    shows: 'reports',
    open: async (page) => {
      await signIn(page, createUser('Vera'));
      await page.goto('/reports');
    },
  },
  {
    name: 'page-for-a-role',
    shows: 'upkeep',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/upkeep');
    },
  },
  {
    name: 'forbidden',
    shows: 'error',
    open: async (page) => {
      await signIn(page, createUser('Vera'));
      await gotoExpecting(page, '/upkeep', 403);
    },
  },
  { name: 'layout-of-its-own', shows: 'guide', open: async (page) => void (await page.goto('/guide')) },
  {
    name: 'page-with-block', shows: 'reports',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'editor'));
      for (const title of ['Order salt', 'Call the plumber']) {
        await page.goto('/tasks/create');
        await page.getByLabel('Title').fill(title);
        await page.getByRole('button', { name: 'Create task' }).click();
        await expect(page).toHaveURL(/\/tasks\/\d+$/);
      }
      await page.goto('/reports');
      await expect(page.locator('[data-region="aside"] ul')).toBeVisible();
    },
  },
  // Made from a draft, `trial/vibe/Overview.html`.
  {
    name: 'dashboard', shows: 'dashboard',
    open: dashboard,
    // What a chart says of its months moves with the clock.
    masked: (page) => [page.locator('[data-says], [data-axis="months"]')],
  },
  {
    name: 'page-from-draft', shows: 'overview',
    open: async (page) => {
      await page.goto('/overview');
      await expect(page.getByRole('heading', { level: 1, name: 'Team overview' })).toBeVisible();
    },
  },
  {
    name: 'list-empty', shows: 'notes/index',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes');
      await expect(page.locator('[data-region="main"]').getByText('You have no')).toBeVisible();
    },
  },
  {
    name: 'list', shows: 'notes/index',
    open: async (page) => {
      await note(page);
      await page.goto('/notes');
      await expect(page.getByRole('link', { name: 'Groceries' })).toBeVisible();
    },
  },
  {
    name: 'create', shows: 'notes/create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes/create');
      await expect(page.getByLabel('Title')).toBeVisible();
    },
  },
  {
    name: 'create-refused', shows: 'notes/create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes/create');
      await page.getByRole('button', { name: 'Create note' }).click();
      await expect(page.locator('[data-error-summary]')).toBeFocused();
    },
  },
  { name: 'show', shows: 'notes/show', open: note },
  {
    name: 'edit', shows: 'notes/edit',
    open: async (page) => {
      await note(page);
      await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Groceries');
    },
  },
  {
    name: 'edit-stale', shows: 'notes/edit',
    open: async (page) => {
      await note(page);
      const edit = `${new URL(page.url()).pathname}/edit`;
      const second = await page.context().newPage();
      for (const one of [page, second]) await one.goto(edit);
      await second.getByLabel('Title').fill('Groceries for Sunday');
      await second.getByRole('button', { name: 'Save note' }).click();
      await expect(second).toHaveURL(/\/notes\/\d+$/);
      await second.close();
      expectAnswer(edit, 409);
      await page.getByRole('button', { name: 'Save note' }).click();
      await expect(page.locator('[data-slot="stale"]')).toBeFocused();
    },
  },
  // The settings are one row that every test shares: these kinds read them, and no
  // test of the suite writes them.
  {
    name: 'settings', shows: 'settings/show',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/settings');
    },
  },
  {
    name: 'settings-edit', shows: 'settings/edit',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/settings/edit');
    },
  },
  {
    name: 'list-every-type', shows: 'tasks/index',
    open: async (page) => {
      await task(page);
      await page.goto('/tasks');
      await expect(page.getByRole('link', { name: 'Ship it' })).toBeVisible();
    },
  },
  { name: 'show-every-type', shows: 'tasks/show', open: task },
  {
    name: 'inbox', shows: 'inbox/index', open: reminded,
    // The day it was run for, and when the notice came, are new each run.
    masked: (page) => [page.locator('[data-slot="inbox-list"] li > div:first-child')],
  },
  { name: 'inbox-empty', shows: 'inbox/index', open: async (page) => { await signedIn(page); await page.goto('/inbox'); } },
  {
    name: 'show-with-files', shows: 'tasks/show',
    open: async (page) => {
      await task(page);
      await attach(page, 'plan.png', 'image/png', PICTURE);
      await attach(page, 'notes.pdf', 'application/pdf', PAPER);
      await expect(page.locator('[data-field="attachments"] li')).toHaveCount(2);
    },
  },
  {
    // Its guard keeps it as it is: its files are shown, and none is added or removed.
    name: 'show-done', shows: 'tasks/show',
    open: async (page) => {
      await task(page);
      await attach(page, 'plan.png', 'image/png', PICTURE);
      await attach(page, 'notes.pdf', 'application/pdf', PAPER);
      await page.getByRole('link', { name: 'Edit' }).click();
      await page.getByLabel('Status').selectOption('done');
      await page.getByRole('button', { name: 'Save task' }).click();
      await expect(page.locator('[data-field="status"]')).toHaveText('Done');
      await expect(page.locator('[data-field="attachments"] li')).toHaveCount(2);
      await expect(page.locator('[data-field="attachments"] form')).toHaveCount(0);
    },
  },
  {
    name: 'action', shows: 'actions/finish-task',
    open: async (page) => {
      await task(page);
      await page.getByRole('link', { name: 'Finish task' }).click();
      await expect(page.getByLabel('Minutes')).toBeVisible();
    },
  },
  {
    name: 'action-refused', shows: 'actions/finish-task',
    open: async (page) => {
      await task(page);
      await page.getByRole('link', { name: 'Finish task' }).click();
      await page.getByRole('button', { name: 'Finish task' }).click();
      await expect(page.locator('[data-error-summary]')).toBeFocused();
    },
  },
  {
    name: 'edit-every-type', shows: 'tasks/edit',
    open: async (page) => {
      await task(page);
      await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Ship it');
    },
  },
  {
    name: 'create-every-type', shows: 'tasks/create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/tasks/create');
      await expect(page.getByLabel('Status')).toHaveValue('todo');
    },
  },
  {
    name: 'form', shows: 'feedback',
    open: async (page) => {
      await page.goto('/feedback');
      await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
    },
  },
  {
    name: 'form-refused', shows: 'feedback',
    open: async (page) => {
      await page.goto('/feedback');
      await page.getByRole('button', { name: 'Send' }).click();
      await expect(page.locator('[data-error-summary]')).toBeVisible();
    },
  },
  {
    name: 'list-numbered', shows: 'parcels/index',
    open: async (page) => {
      await parcel(page);
      await page.goto('/parcels');
      await numbered(page);
    },
  },
  {
    name: 'show-numbered', shows: 'parcels/show',
    open: async (page) => {
      await parcel(page);
      await numbered(page);
    },
  },
  {
    name: 'create-ruled', shows: 'parcels/create',
    // Each rule of a field, refused in its own words, with what was typed.
    open: async (page) => {
      await signedIn(page);
      await page.goto('/parcels/create');
      await page.getByLabel('Barcode').fill('1235');
      await page.getByLabel('Year').fill('1899');
      await page.getByLabel('Weight').fill('0');
      await page.getByRole('button', { name: 'Create parcel' }).click();
      await expect(page.locator('[data-error-summary]')).toBeVisible();
    },
  },
  {
    name: 'edit-ruled', shows: 'parcels/edit',
    open: async (page) => {
      await parcel(page);
      await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Barcode')).toHaveValue('1236');
    },
  },
  { name: 'list-shared', shows: 'announcements/index', open: (page) => announced(page, '/announcements'), masked: searched },
  // As a user with no role: nothing offers to add one.
  {
    name: 'list-shared-reader', shows: 'announcements/index',
    open: (page) => announced(page, '/announcements', 'Hugo'),
    masked: searched,
  },
  { name: 'show-shared', shows: 'announcements/show', open: (page) => announcement(page) },
  {
    name: 'action-staff-role', shows: 'actions/assign-announcement',
    // A member held to a role. The control is closed, so none of whom it offers is drawn.
    open: async (page) => {
      await announcement(page);
      await page.getByRole('link', { name: 'Assign' }).click();
      await expect(page).toHaveURL(/\/assign-announcement$/);
    },
  },
  {
    name: 'action-staff', shows: 'actions/pass-announcement',
    // Its choices are every member the suite has made, so the control is masked.
    open: async (page) => {
      await announcement(page);
      await page.getByRole('link', { name: 'Pass on' }).click();
      await expect(page).toHaveURL(/\/pass-announcement$/);
      await expect(page.getByLabel('To', { exact: true })).toBeVisible();
    },
    masked: (page) => [page.getByLabel('To', { exact: true })],
  },
  {
    name: 'public-list', shows: 'bulletin',
    // The announcements for anyone, signed out, with the one posted for it alone.
    open: async (page) => {
      const tag = randomBytes(6).toString('hex');
      await announcement(page, tag);
      await page.context().clearCookies();
      await page.goto(`/bulletin?search=${tag}`);
      await expect(page.getByText('The yard floods')).toBeVisible();
    },
    masked: searched,
  },
  {
    name: 'public-row', shows: 'notice',
    // What anyone sees of the announcement, signed out.
    open: async (page) => {
      await announcement(page);
      const path = new URL(page.url()).pathname.replace('/announcements/', '/notices/');
      await page.context().clearCookies();
      await page.goto(path);
    },
  },
  // A crud with no form for a new row: a visitor's inquiry, as an admin reads it.
  {
    name: 'list-uncreated', shows: 'inquiries/index',
    open: inquired,
    // The search holds the inquiry's tag.
    masked: searched,
  },
  {
    name: 'show-uncreated', shows: 'inquiries/show',
    open: inquiry,
    // The question holds the inquiry's tag; its cell is as wide as the card's.
    masked: (page) => [page.locator('[data-field="question"]')],
  },
  {
    name: 'edit-uncreated', shows: 'inquiries/edit',
    open: async (page) => {
      await inquiry(page);
      await page.goto(`${new URL(page.url()).pathname}/edit`);
      await expect(page.getByLabel('Question')).toHaveValue(/^Is the yard open on Sunday\? /);
    },
    masked: (page) => [page.getByLabel('Question')],
  },
  {
    name: 'calculator', shows: 'loan-calculator',
    // A loan's payment, for anyone, worked out from the defaults the server drew.
    open: async (page) => {
      await page.goto('/loan');
      await expect(page.locator('output').last()).toHaveText('$355.57');
    },
  },
  {
    name: 'action-public', shows: 'actions/ask-about-notice',
    // A visitor's form on a notice, signed out, in the public layout.
    open: async (page) => {
      await announcement(page);
      const path = new URL(page.url()).pathname.replace('/announcements/', '/notices/');
      await page.context().clearCookies();
      await page.goto(path);
      await page.getByRole('link', { name: 'Ask about it' }).click();
      await expect(page).toHaveURL(/\/ask-about-notice$/);
    },
  },
  { name: 'public-not-found', shows: 'error-public', open: async (page) => void (await gotoExpecting(page, '/notices/0', 404)) },
  {
    name: 'print-row', shows: 'task-sheet',
    open: async (page) => {
      await task(page);
      await page.goto(`${new URL(page.url()).pathname}/sheet`);
    },
  },
  {
    name: 'print-card', shows: 'task-card',
    open: async (page) => {
      await task(page);
      await page.goto(`${new URL(page.url()).pathname}/card`);
    },
  },
  {
    name: 'print-not-found', shows: 'error-print',
    open: async (page) => {
      await signedIn(page);
      await gotoExpecting(page, '/tasks/0/sheet', 404);
    },
  },
  {
    name: 'row-by-key', shows: 'parcel-label',
    open: async (page) => {
      await parcel(page);
      const number = await page.getByText(/^P-\d{5,}$/).innerText();
      await page.goto(`/labels/${number}`);
      await numbered(page);
    },
  },
  {
    name: 'create-shared', shows: 'announcements/create',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/announcements/create');
      await expect(page.getByLabel('Title')).toBeVisible();
    },
  },
  {
    name: 'edit-shared', shows: 'announcements/edit',
    open: async (page) => {
      await announcement(page);
      await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('The yard floods');
    },
  },
  {
    name: 'form-for-a-role', shows: 'handover',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'editor'));
      await page.goto('/handover');
      await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
    },
  },
  {
    name: 'module-list', shows: 'books/index',
    open: async (page) => {
      await book(page);
      await page.goto('/books');
      await expect(page.getByRole('link', { name: 'Emma' })).toBeVisible();
    },
  },
  {
    name: 'module-create', shows: 'books/create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/books/create');
      await expect(page.getByLabel('Status')).toHaveValue('unread');
    },
  },
  { name: 'module-show', shows: 'books/show', open: book },
  {
    name: 'module-edit', shows: 'books/edit',
    open: async (page) => {
      await book(page);
      await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Emma');
    },
  },
  {
    name: 'list-reference', shows: 'loans/index',
    open: async (page) => {
      await loan(page);
      await page.goto('/loans');
      await expect(page.getByRole('link', { name: 'Grace' })).toBeVisible();
    },
  },
  {
    name: 'create-reference', shows: 'loans/create',
    open: async (page) => {
      await book(page);
      await page.goto('/loans/create');
      await expect(page.getByLabel('Book')).toHaveValue('');
    },
  },
  { name: 'show-reference', shows: 'loans/show', open: loan },
  {
    name: 'edit-reference', shows: 'loans/edit',
    open: async (page) => {
      await loan(page);
      await page.locator('[data-slot="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Due at')).toHaveValue('2027-01-15T09:30');
    },
    // The book is offered by its id, which moves from run to run.
    masked: (page) => [page.getByLabel('Book')],
  },
  {
    name: 'delete-refused', shows: 'books/show',
    open: async (page) => {
      await loan(page);
      await page.goto('/books');
      await page.getByRole('link', { name: 'Emma' }).click();
      await page.locator('[data-slot="actions"]').getByRole('button', { name: 'Delete' }).click();
      await expect(page.locator('[data-slot="actions"]').getByRole('alert')).toBeVisible();
    },
  },
  {
    name: 'list-filtered', shows: 'open-tasks',
    open: async (page) => {
      await signedIn(page);
      await taskDue(page, 'Water the plants', '2027-01-20', 'todo');
      await taskDue(page, 'File the taxes', '2027-01-15', 'todo');
      await taskDue(page, 'Mend the gate', '2027-01-10', 'done');
      await page.goto('/open-tasks?status=todo');
      await expect(page.getByRole('link', { name: 'File the taxes' })).toBeVisible();
    },
  },
  {
    name: 'list-for-roles', shows: 'urgent-announcements',
    open: (page) => announced(page, '/urgent-announcements'),
    masked: searched,
  },
  {
    name: 'members', shows: 'staff',
    open: async (page) => {
      const grace = createUser('Grace', 'editor');
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto(`/staff?search=${grace.email}`);
      await expect(page.getByRole('cell', { name: 'Grace', exact: true })).toBeVisible();
      // The email is new each run, and its width moves the columns.
      await page.getByRole('cell', { name: grace.email }).evaluate((one) => void (one.textContent = 'grace@example.com'));
    },
    masked: searched,
  },
  {
    name: 'members-refused', shows: 'staff',
    // A search no one matches, so the list is the same every run.
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/staff?search=nobody-at-all');
      await page.getByRole('button', { name: 'Add' }).click();
      await expect(page.locator('[data-error-summary]')).toBeVisible();
    },
  },
  {
    name: 'member', shows: 'staff/member',
    open: async (page) => {
      const grace = createUser('Grace', 'editor');
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto(`/staff?search=${grace.email}`);
      await page.getByRole('link', { name: 'Grace', exact: true }).click();
      await expect(page.getByRole('button', { name: 'Turn off' })).toBeVisible();
      // The email is new each run.
      await page.locator('[data-field="email"]').evaluate((one) => void (one.textContent = 'grace@example.com'));
    },
  },
  {
    name: 'member-said', shows: 'staff/member',
    // What the page says after a member's role is changed.
    open: async (page) => {
      const grace = createUser('Grace', 'editor');
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto(`/staff?search=${grace.email}`);
      await page.getByRole('link', { name: 'Grace', exact: true }).click();
      await expect(page.locator('[data-view="staff/member"]')).toBeVisible();
      await page.getByRole('combobox', { name: 'Role' }).selectOption({ label: 'Admin' });
      await page.getByRole('button', { name: 'Change the role' }).click();
      await expect(page.getByRole('status').filter({ hasText: 'Grace now has the role Admin.' })).toBeVisible();
      await page.locator('[data-field="email"]').evaluate((one) => void (one.textContent = 'grace@example.com'));
    },
  },
  {
    name: 'invited', shows: 'members/invited',
    open: async (page) => {
      await page.goto(await invited(page));
      await expect(page.getByRole('heading', { name: 'Set your password' })).toBeVisible();
    },
  },
  {
    name: 'invited-refused', shows: 'error-public',
    // A link once used is refused in the layout of the page it leads to.
    open: async (page) => {
      const link = await invited(page);
      await choosePassword(page, link, person('Grace').password);
      expectAnswer(link, 403);
      await page.goto(link);
      await expect(page.getByText('This link was used or is out of date.')).toBeVisible();
    },
  },
];
