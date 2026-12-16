/**
 * The kinds of page the recipes write, each with how to reach it. The
 * `audit` and `visual` projects both walk this list, so a kind cannot be
 * audited and not drawn. The census (`census.ts`) holds the list to the
 * trial's surface: a page with no kind here fails the suite.
 *
 * Each kind makes its own user, so it sees only the rows it made, whatever
 * ran before it. What a kind shows that changes from run to run (the user's
 * email) is in its `masked`.
 */

import { randomBytes } from 'node:crypto';

import { createUser, signIn, submitSignIn } from './account';
import { expect, gotoExpecting, type Locator, type Page } from './guard';

/** One kind of page. */
export interface Kind {
  /** Its name: the test's, and the baseline's file. */
  name: string;
  /** The page it shows, as the surface names it: `notes/Index`. */
  component: string;
  /** Brings `page` to the kind, as a new user where it needs one. */
  open: (page: Page) => Promise<void>;
  /** What on it changes from run to run. */
  masked?: (page: Page) => Locator[];
}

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
  await page.getByLabel('Book').selectOption({ label: 'Emma' });
  await page.getByLabel('Due at').fill('2027-01-15T09:30');
  await page.getByLabel('Returned at').fill('2027-01-12T18:05');
  await page.getByRole('button', { name: 'Create loan' }).click();
  await expect(page).toHaveURL(/\/loans\/\d+$/);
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

/** The search's input, which holds the tag. */
const searched = (page: Page) => [page.getByRole('searchbox')];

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

/** Creates a task through the form, and lands on its page. */
async function taskDue(page: Page, title: string, due: string, status: string): Promise<void> {
  await page.goto('/tasks/create');
  await page.getByLabel('Title').fill(title);
  await page.getByLabel('Due').fill(due);
  await page.getByLabel('Status').selectOption(status);
  await page.getByRole('button', { name: 'Create task' }).click();
  await expect(page).toHaveURL(/\/tasks\/\d+$/);
}

export const KINDS: readonly Kind[] = [
  { name: 'home', component: 'Welcome', open: async (page) => void (await page.goto('/')) },
  { name: 'not-found', component: 'Error', open: async (page) => void (await gotoExpecting(page, '/no-such-page', 404)) },
  { name: 'sign-in', component: 'auth/SignIn', open: async (page) => void (await page.goto('/sign-in')) },
  {
    name: 'sign-in-refused', component: 'auth/SignIn',
    // An address with no account is refused in the same words as a wrong
    // password, and is the same every run.
    open: async (page) => {
      await submitSignIn(page, 'nobody@example.com', 'not-a-password');
      await expect(page.locator('#field-email-error')).toBeVisible();
    },
  },
  {
    name: 'account', component: 'Account',
    open: signedIn,
    masked: (page) => [page.locator('[data-region="main"] [data-slot="card-description"]')],
  },
  {
    name: 'page', component: 'Reports',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/reports');
      await expect(page.getByRole('heading', { level: 1, name: 'Reports' })).toBeVisible();
    },
  },
  // Made from a draft, `trial/vibe/Overview.tsx`.
  {
    name: 'page-with-block', component: 'Reports',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'editor'));
      for (const title of ['Order salt', 'Call the plumber']) {
        await page.goto('/tasks/create');
        await page.getByLabel('Title').fill(title);
        await page.getByRole('button', { name: 'Create task' }).click();
        await expect(page).toHaveURL(/\/tasks\/\d+$/);
      }
      await page.goto('/reports');
      await expect(page.locator('[data-slot="block-your-tasks"]')).toBeVisible();
    },
  },
  {
    name: 'page-from-draft',
    component: 'Overview',
    open: async (page) => {
      await page.goto('/overview');
      await expect(page.getByRole('heading', { level: 1, name: 'Team overview' })).toBeVisible();
    },
  },
  {
    name: 'list-empty', component: 'notes/Index',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes');
      await expect(page.locator('[data-slot="empty-state"]')).toBeVisible();
    },
  },
  {
    name: 'list', component: 'notes/Index',
    open: async (page) => {
      await note(page);
      await page.goto('/notes');
      await expect(page.getByRole('link', { name: 'Groceries' })).toBeVisible();
    },
  },
  {
    name: 'create', component: 'notes/Create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes/create');
      await expect(page.getByLabel('Title')).toBeVisible();
    },
  },
  {
    name: 'create-refused', component: 'notes/Create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/notes/create');
      await page.getByRole('button', { name: 'Create note' }).click();
      await expect(page.locator('[data-slot="error-summary"]')).toBeFocused();
    },
  },
  { name: 'show', component: 'notes/Show', open: note },
  {
    name: 'edit', component: 'notes/Edit',
    open: async (page) => {
      await note(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Groceries');
    },
  },
  {
    name: 'list-every-type', component: 'tasks/Index',
    open: async (page) => {
      await task(page);
      await page.goto('/tasks');
      await expect(page.getByRole('link', { name: 'Ship it' })).toBeVisible();
    },
  },
  { name: 'show-every-type', component: 'tasks/Show', open: task },
  {
    name: 'edit-every-type', component: 'tasks/Edit',
    open: async (page) => {
      await task(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Ship it');
    },
  },
  {
    name: 'create-every-type', component: 'tasks/Create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/tasks/create');
      await expect(page.getByLabel('Status')).toHaveValue('todo');
    },
  },
  {
    name: 'module-list', component: 'books/Index',
    open: async (page) => {
      await book(page);
      await page.goto('/books');
      await expect(page.getByRole('link', { name: 'Emma' })).toBeVisible();
    },
  },
  {
    name: 'module-create', component: 'books/Create',
    open: async (page) => {
      await signedIn(page);
      await page.goto('/books/create');
      await expect(page.getByLabel('Status')).toHaveValue('unread');
    },
  },
  { name: 'module-show', component: 'books/Show', open: book },
  {
    name: 'module-edit', component: 'books/Edit',
    open: async (page) => {
      await book(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('Emma');
    },
  },
  {
    name: 'list-reference', component: 'loans/Index',
    open: async (page) => {
      await loan(page);
      await page.goto('/loans');
      await expect(page.getByRole('link', { name: 'Grace' })).toBeVisible();
    },
  },
  {
    name: 'create-reference', component: 'loans/Create',
    open: async (page) => {
      await book(page);
      await page.goto('/loans/create');
      await expect(page.getByLabel('Book')).toHaveValue('');
    },
  },
  { name: 'show-reference', component: 'loans/Show', open: loan },
  {
    name: 'edit-reference', component: 'loans/Edit',
    open: async (page) => {
      await loan(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Due at')).toHaveValue('2027-01-15T09:30');
    },
  },
  {
    name: 'delete-refused', component: 'books/Show',
    open: async (page) => {
      await loan(page);
      await page.goto('/books');
      await page.getByRole('link', { name: 'Emma' }).click();
      await page.locator('[data-region="actions"]').getByRole('button', { name: 'Delete' }).click();
      await expect(page.locator('[data-region="actions"]').getByRole('alert')).toBeVisible();
    },
  },
  {
    name: 'list-filtered', component: 'OpenTasks',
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
    name: 'form', component: 'Feedback',
    open: async (page) => {
      await page.goto('/feedback');
      await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
    },
  },
  {
    name: 'form-refused', component: 'Feedback',
    open: async (page) => {
      await page.goto('/feedback');
      await page.getByRole('button', { name: 'Send' }).click();
      await expect(page.locator('[data-slot="error-summary"]')).toBeVisible();
    },
  },
  {
    name: 'list-numbered', component: 'parcels/Index',
    open: async (page) => {
      await parcel(page);
      await page.goto('/parcels');
      await numbered(page);
    },
  },
  {
    name: 'show-numbered', component: 'parcels/Show',
    open: async (page) => {
      await parcel(page);
      await numbered(page);
    },
  },
  {
    name: 'create-ruled', component: 'parcels/Create',
    // Each rule of a field, refused in its own words, with what was typed.
    open: async (page) => {
      await signedIn(page);
      await page.goto('/parcels/create');
      await page.getByLabel('Barcode').fill('1235');
      await page.getByLabel('Year').fill('1899');
      await page.getByLabel('Weight').fill('0');
      await page.getByRole('button', { name: 'Create parcel' }).click();
      await expect(page.locator('[data-slot="error-summary"]')).toBeVisible();
    },
  },
  {
    name: 'edit-ruled', component: 'parcels/Edit',
    open: async (page) => {
      await parcel(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Barcode')).toHaveValue('1236');
    },
  },
  { name: 'list-shared', component: 'announcements/Index', open: (page) => announced(page, '/announcements'), masked: searched },
  // As a user with no role: nothing offers to add one.
  {
    name: 'list-shared-reader', component: 'announcements/Index',
    open: (page) => announced(page, '/announcements', 'Hugo'),
    masked: searched,
  },
  { name: 'show-shared', component: 'announcements/Show', open: (page) => announcement(page) },
  {
    name: 'create-shared', component: 'announcements/Create',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/announcements/create');
      await expect(page.getByLabel('Title')).toBeVisible();
    },
  },
  {
    name: 'edit-shared', component: 'announcements/Edit',
    open: async (page) => {
      await announcement(page);
      await page.locator('[data-region="actions"]').getByRole('link', { name: 'Edit' }).click();
      await expect(page.getByLabel('Title')).toHaveValue('The yard floods');
    },
  },
  {
    name: 'list-for-roles', component: 'UrgentAnnouncements',
    open: (page) => announced(page, '/urgent-announcements'),
    masked: searched,
  },
  {
    name: 'form-for-a-role', component: 'Handover',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'editor'));
      await page.goto('/handover');
      await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
    },
  },
  {
    name: 'page-for-a-role', component: 'Upkeep',
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/upkeep');
      await expect(page.getByRole('heading', { level: 1, name: 'Upkeep' })).toBeVisible();
    },
  },
  {
    name: 'members', component: 'Staff',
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
    name: 'members-refused', component: 'Staff',
    // A search no one matches, so the list is the same every run.
    open: async (page) => {
      await signIn(page, createUser('Vera', 'admin'));
      await page.goto('/staff?search=nobody-at-all');
      await page.getByRole('button', { name: 'Add' }).click();
      await expect(page.locator('[data-slot="error-summary"]')).toBeVisible();
    },
  },
  {
    name: 'forbidden', component: 'Error',
    open: async (page) => {
      await signedIn(page);
      await gotoExpecting(page, '/upkeep', 403);
    },
  },
];
