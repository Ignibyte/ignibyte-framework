/**
 * The guard every spec runs under (CONSTITUTION §7), carried from
 * rustal-nextgen's suite.
 *
 * Every page a test opens reports four things, and the test fails on any of
 * them, naming the page and what it reported:
 *
 * - each `securitypolicyviolation` event: an inline script blocked, a script
 *   from a host the policy does not allow;
 * - each console message of type `error`; when it is Chromium's report of a
 *   content security policy refusal, the line names the directive that
 *   refused it, such as `img-src through default-src 'self'` for a `data:`
 *   image under a policy with no `img-src`;
 * - each uncaught error;
 * - each document answered without a `content-security-policy` header, or
 *   with one that allows `'unsafe-inline'` or `'unsafe-eval'`;
 * - the region census: each page still open when the test ends, and each
 *   page a spec hands to `checkRegions`, that has a layout (any
 *   `data-region` element) must have every region of that layout
 *   exactly once, and no other. The page names its layout, and whose page it
 *   is, in the meta `tessera-layout` (`app-42`), and a layout's regions are in
 *   `trial/src/page/mod.rs`.
 *
 * So no page can grow an inline script or a foreign asset that the browser
 * refuses while the page looks fine, throw while its screenshot matches, or
 * lose the site's policy without a violation to show it.
 *
 * One console error is a page's answer, not a fault: Chromium reports a
 * document answered with an error status (`Failed to load resource: the
 * server responded with a status of 404 …`). A spec that opens such a page on
 * purpose opens it with `gotoExpecting(page, url, status)`, and the guard
 * drops exactly that one report, for that URL and that status.
 *
 * One more is the host's, not the page's: another stack's containers join
 * and leave `docker0`, and Chromium fails a load in flight with
 * `net::ERR_NETWORK_CHANGED`, even to the loopback. Its report is no fault, a
 * `page.goto` it breaks is opened once more (`steady`), and the test carries
 * an annotation, `network-changed`, with how many it saw.
 *
 * Specs import `test` and `expect` from here instead of `@playwright/test`
 * (everything else is re-exported unchanged). The guard covers the test's own
 * context and every context the test opens with `browser.newContext`. Its own
 * spec, `functional/guard.spec.ts`, plants each case and checks that no spec
 * imports `test` from Playwright directly.
 */

import { readFileSync } from 'node:fs';
import path from 'node:path';
import { test as base, expect, type Browser, type BrowserContext, type Page, type Response } from '@playwright/test';
import { trial } from './trial';

export * from '@playwright/test';

/** The CSP violations the pages of the running test reported, in order. */
const violations: string[] = [];

/** The console errors and uncaught errors of the running test, in order. */
const consoleErrors: string[] = [];

/** The documents of the running test without a strict policy, in order. */
const policyFaults: string[] = [];

/** The policy checks of the running test still reading a document's headers. */
const policyChecks: Promise<void>[] = [];

/** The pages of the running test whose regions are not the layout's, in order. */
const regionFaults: string[] = [];

/** The contexts of the running test, whose open pages are counted at its end. */
const contexts: BrowserContext[] = [];

/** The regions of the layout named `layout`, read from the Rust that draws it. */
function layoutRegions(layout: string): string[] {
  const file = path.join(trial, 'src/page/layouts.rs');
  const own = new RegExp(`name: "${layout}",\\s+regions: &\\[([^\\]]*)\\]`).exec(readFileSync(file, 'utf8'))?.[1];
  const regions = [...(own ?? '').matchAll(/"([^"]+)"/g)].map(([, name]) => name);
  if (regions.length === 0) {
    throw new Error(`${file} names no region of the layout \`${layout}\``);
  }
  return regions;
}

/**
 * What is wrong with the regions `found` on the page at `url`, whose layout
 * is named `layout`, one line each. A page with neither a name nor a region
 * has no layout, and is not counted.
 */
function censusFaults(url: string, layout: string | null, found: string[]): string[] {
  if (layout === null) return found.length === 0 ? [] : [`${url}: it has regions and names no layout`];
  const regions = layoutRegions(layout);
  const faults: string[] = [];
  for (const name of regions) {
    const count = found.filter((region) => region === name).length;
    if (count === 0) faults.push(`${url}: the region \`${name}\` is missing`);
    if (count > 1) faults.push(`${url}: the region \`${name}\` is there ${count} times`);
  }
  for (const name of new Set(found)) {
    if (!regions.includes(name)) faults.push(`${url}: \`${name}\` is not a region of the layout`);
  }
  return faults;
}

/**
 * Counts the regions of `page` as it is now, and records what is wrong. The
 * guard does this for every page still open when a test ends; a spec calls
 * it for a page it is about to leave.
 */
export async function checkRegions(page: Page): Promise<void> {
  if (page.isClosed()) return;
  const found = await page
    .locator('[data-region]')
    .evaluateAll((elements) => elements.map((element) => element.getAttribute('data-region') ?? ''));
  const named = page.locator('meta[name="tessera-layout"]');
  const layout = (await named.count()) === 0 ? null : await named.first().getAttribute('content');
  regionFaults.push(...censusFaults(page.url(), layout?.replace(/-[a-z0-9]+$/, '') ?? null, found));
}

/** The region faults recorded so far, taken as `takeViolations` takes. */
export function takeRegionFaults(): string[] {
  return regionFaults.splice(0, regionFaults.length);
}

/** The sources no document's policy may allow. */
const UNSAFE_SOURCES = ["'unsafe-inline'", "'unsafe-eval'"];

/** Records a fault unless `response`, a document, carries a strict policy. */
async function checkPolicy(response: Response): Promise<void> {
  const url = response.url();
  try {
    const policy = await response.headerValue('content-security-policy');
    if (policy === null) {
      policyFaults.push(`${url}: no content-security-policy header`);
      return;
    }
    for (const source of UNSAFE_SOURCES) {
      if (policy.includes(source)) {
        policyFaults.push(`${url}: its content-security-policy allows ${source}`);
      }
    }
  } catch (error) {
    policyFaults.push(`${url}: its headers could not be read: ${String(error)}`);
  }
}

/**
 * ` (content security policy, <directive>)` when `text` is Chromium's report
 * of a refusal by the content security policy, naming the directive the
 * policy holds and, when the refused kind fell back to it, that kind's own
 * (`img-src through default-src 'self'`); `''` for any other text.
 */
function refusedBy(text: string): string {
  const directive = /violates the following Content Security Policy directive: "([^"]+)"/.exec(text)?.[1];
  if (directive === undefined) return '';
  const fallback = /Note that '([a-z-]+)' was not explicitly set/.exec(text)?.[1];
  const named = fallback === undefined ? directive : `${fallback} through ${directive}`;
  return ` (content security policy, ${named})`;
}

/** The error answers the running test opened on purpose, each dropped once. */
const expectedAnswers: { url: string; status: number }[] = [];

/**
 * What Chromium says of a load the host's network broke: another stack's
 * containers joined or left `docker0` while it was in flight.
 */
const NETWORK_CHANGED = 'net::ERR_NETWORK_CHANGED';

/** How many loads the host's network broke in the running test. */
let networkChanges = 0;

/** Whether `text` is Chromium's console report of a load the host's network broke, and nothing else. */
function hostChanged(text: string): boolean {
  return text === `Failed to load resource: ${NETWORK_CHANGED}`;
}

/** How many loads the host's network broke so far, taken as `takeViolations` takes. */
export function takeNetworkChanges(): number {
  const seen = networkChanges;
  networkChanges = 0;
  return seen;
}

/**
 * Makes `page.goto` open its page once more when the host's network broke
 * the first load. A second such failure, or any other, is thrown as it was.
 */
export function steady(page: Pick<Page, 'goto'>): void {
  const goto = page.goto.bind(page);
  page.goto = async (url, options) => {
    try {
      return await goto(url, options);
    } catch (error) {
      if (!String(error).includes(NETWORK_CHANGED)) throw error;
      networkChanges += 1;
      return goto(url, options);
    }
  };
}

/** The contexts already reporting, so none reports twice. */
const guarded = new WeakSet<BrowserContext>();

/** The name of the function the pages report their violations through. */
const BINDING = '__ignibyteCspViolation';

/** Makes every page of `context` report its violations, console errors and uncaught errors. */
async function guardContext(context: BrowserContext): Promise<void> {
  if (!contexts.includes(context)) {
    contexts.push(context);
  }
  if (guarded.has(context)) {
    return;
  }
  guarded.add(context);
  context.on('page', steady);
  for (const open of context.pages()) steady(open);
  context.on('console', (message) => {
    if (message.type() === 'error') {
      if (hostChanged(message.text())) {
        networkChanges += 1;
        return;
      }
      const expected = expectedAnswers.findIndex(
        ({ url, status }) =>
          message.location().url === url &&
          message.text().startsWith(`Failed to load resource: the server responded with a status of ${status} (`),
      );
      if (expected >= 0) {
        expectedAnswers.splice(expected, 1);
        return;
      }
      const text = message.text();
      consoleErrors.push(`${message.page()?.url() ?? 'a worker'}: console error${refusedBy(text)}: ${text}`);
    }
  });
  context.on('response', (response) => {
    if (response.request().resourceType() === 'document') {
      policyChecks.push(checkPolicy(response));
    }
  });
  context.on('weberror', (error) => {
    consoleErrors.push(`${error.page()?.url() ?? 'a worker'}: uncaught: ${error.error().message}`);
  });
  await context.exposeBinding(BINDING, ({ frame }, report: string) => {
    violations.push(`${frame.url()}: ${report}`);
  });
  await context.addInitScript((binding: string) => {
    document.addEventListener(
      'securitypolicyviolation',
      (event) => {
        const report = (window as unknown as Record<string, (text: string) => void>)[binding];
        const where = event.sourceFile ? ` (${event.sourceFile}:${event.lineNumber})` : '';
        report(`${event.effectiveDirective} blocked ${event.blockedURI || 'an inline script'}${where}`);
      },
      true,
    );
  }, BINDING);
}

/**
 * The CSP violations reported so far in the running test, which it takes: the
 * list is empty afterwards. Only the guard's own spec needs this, to show that
 * a violation is caught without failing on it.
 */
export function takeViolations(): string[] {
  return violations.splice(0, violations.length);
}

/** The console errors and uncaught errors reported so far, taken as `takeViolations` takes. */
export function takeConsoleErrors(): string[] {
  return consoleErrors.splice(0, consoleErrors.length);
}

/**
 * The documents reported so far without a strict policy, taken as
 * `takeViolations` takes, once every pending check has read its headers.
 */
export async function takePolicyFaults(): Promise<string[]> {
  await Promise.all(policyChecks.splice(0, policyChecks.length));
  return policyFaults.splice(0, policyFaults.length);
}

/**
 * How many error answers declared by `gotoExpecting` Chromium has not
 * reported yet. Only the guard's own spec needs this, to see that a declared
 * answer was reported and dropped.
 */
export function pendingAnswers(): number {
  return expectedAnswers.length;
}

/**
 * Declares that a request the page is about to make to `url` answers
 * `status` on purpose, such as a form Tessera sends that answers 419.
 * Chromium's console report of that one answer is not an error; any other
 * is.
 */
export function expectAnswer(url: string, status: number): void {
  expectedAnswers.push({ url: new URL(url, test.info().project.use.baseURL).href, status });
}

/**
 * Opens `url`, which answers `status` on purpose (the not-found page), and
 * fails unless it does, as `expectAnswer` declares it.
 */
export async function gotoExpecting(page: Page, url: string, status: number): Promise<Response> {
  expectAnswer(url, status);
  const response = await page.goto(url);
  expect(response, `opening ${url}`).not.toBeNull();
  expect(response?.status(), `the status ${url} answers`).toBe(status);
  return response as Response;
}

/** Every context `browser` opens from now on reports what it sees. */
function guardBrowser(browser: Browser): void {
  const open = browser.newContext.bind(browser);
  browser.newContext = async (options) => {
    const context = await open(options);
    await guardContext(context);
    return context;
  };
}

export const test = base.extend<{ guard: void }, { guardedBrowser: Browser }>({
  guardedBrowser: [
    async ({ browser }, use) => {
      guardBrowser(browser);
      await use(browser);
    },
    { scope: 'worker' },
  ],
  guard: [
    async ({ guardedBrowser, context }, use) => {
      void guardedBrowser;
      violations.length = 0;
      consoleErrors.length = 0;
      networkChanges = 0;
      expectedAnswers.length = 0;
      policyFaults.length = 0;
      policyChecks.length = 0;
      regionFaults.length = 0;
      contexts.length = 0;
      await guardContext(context);
      await use();
      for (const open of contexts.flatMap((each) => each.pages())) {
        await checkRegions(open);
      }
      const faults = await takePolicyFaults();
      if (networkChanges > 0) {
        test.info().annotations.push({
          type: 'network-changed',
          description: `${networkChanges} load(s) broken by the host's network, opened again or not the page's`,
        });
      }
      expect(violations, 'the pages this test opened reported content security policy violations').toEqual([]);
      expect(consoleErrors, 'the pages this test opened reported console errors or uncaught errors').toEqual([]);
      expect(faults, 'the documents this test opened did not carry a strict content security policy').toEqual([]);
      expect(regionFaults, "the pages this test opened do not have the layout's regions").toEqual([]);
    },
    { auto: true },
  ],
});
