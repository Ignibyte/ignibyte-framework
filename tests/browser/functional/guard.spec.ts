/**
 * The guard's own spec: each case it catches is planted here, on a page that
 * `page.route` serves on the site's origin, so no request reaches the server.
 * Each test takes what it planted, so it passes only if the guard caught it.
 * A planted page that runs an inline script carries no policy, so its test
 * also takes that fault. And no spec, in any project, may import `test`
 * from Playwright directly, around the guard.
 */

import { readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  checkRegions,
  expect,
  gotoExpecting,
  pendingAnswers,
  steady,
  takeConsoleErrors,
  takeNetworkChanges,
  takePolicyFaults,
  takeRegionFaults,
  takeViolations,
  test,
  type Page,
} from '../guard';

/** Serves `html` at `/__planted/<name>` with `headers`, and opens it. */
async function plant(page: Page, name: string, html: string, headers: Record<string, string> = {}): Promise<void> {
  await page.route(`**/__planted/${name}`, (route) =>
    route.fulfill({ contentType: 'text/html', headers, body: html }),
  );
  await page.goto(`/__planted/${name}`);
}

/** Waits until `take` has reported a line containing `needle`, and returns every line it took. */
async function caught(take: () => string[], needle: string): Promise<string[]> {
  const seen: string[] = [];
  await expect
    .poll(() => {
      seen.push(...take());
      return seen.join('\n');
    })
    .toContain(needle);
  return seen;
}

/** A strict policy, for planted pages that run no script. */
const STRICT = "default-src 'self'";

/** Expects exactly one policy fault: `name`'s planted page, with `problem`. */
async function policyFault(name: string, problem: string): Promise<void> {
  const faults = await takePolicyFaults();
  expect(faults).toHaveLength(1);
  expect(faults[0]).toContain(`/__planted/${name}: ${problem}`);
}

test('an inline script under a policy is caught', async ({ page }) => {
  await plant(page, 'csp', '<!doctype html><title>csp</title><script>document.title = "ran";</script>', {
    'Content-Security-Policy': "script-src 'none'",
  });
  await caught(takeViolations, 'script-src-elem blocked inline');
  // Chromium also logs the refusal; that line is the same violation.
  for (const line of takeConsoleErrors()) {
    expect(line).toContain('Content Security Policy');
  }
});

test('a content security policy refusal names its directive', async ({ page }) => {
  // A data: image under a policy with no img-src.
  const pixel = 'data:image/gif;base64,R0lGODlhAQABAAAAACw=';
  await plant(page, 'refused-image', `<!doctype html><title>refused</title><img alt="" src="${pixel}">`, {
    'Content-Security-Policy': STRICT,
  });
  const seen = await caught(takeConsoleErrors, "console error (content security policy, img-src through default-src 'self'): ");
  expect(seen.join('\n')).toContain('/__planted/refused-image');
  await caught(takeViolations, 'img-src blocked data');
});

test('a console error is caught', async ({ page }) => {
  await plant(page, 'console', '<!doctype html><title>console</title><script>console.error("planted console error");</script>');
  await caught(takeConsoleErrors, 'console error: planted console error');
  await policyFault('console', 'no content-security-policy header');
});

test("the host's network change is no fault, and another load's failure is", async ({ page }) => {
  const changed = 'Failed to load resource: net::ERR_NETWORK_CHANGED';
  const refused = 'Failed to load resource: net::ERR_CONNECTION_REFUSED';
  const script = `console.error(${JSON.stringify(changed)}); console.error(${JSON.stringify(refused)});`;
  await plant(page, 'changed', `<!doctype html><title>changed</title><script>${script}</script>`);
  const seen = await caught(takeConsoleErrors, refused);
  expect(seen.join('\n')).not.toContain('ERR_NETWORK_CHANGED');
  expect(takeNetworkChanges()).toBe(1);
  await policyFault('changed', 'no content-security-policy header');
});

test("a page the host's network broke is opened once more, and only once", async () => {
  /** A stand-in page whose `goto` throws each of `errors` in turn, then opens. */
  function failing(...errors: string[]): { page: Pick<Page, 'goto'>; calls: () => number } {
    let calls = 0;
    const page: Pick<Page, 'goto'> = {
      goto: async () => {
        const error = errors[calls];
        calls += 1;
        if (error !== undefined) throw new Error(`page.goto: ${error} at http://127.0.0.1/`);
        return null;
      },
    };
    steady(page);
    return { page, calls: () => calls };
  }
  const once = failing('net::ERR_NETWORK_CHANGED');
  await once.page.goto('/');
  expect(once.calls()).toBe(2);
  expect(takeNetworkChanges()).toBe(1);
  const twice = failing('net::ERR_NETWORK_CHANGED', 'net::ERR_NETWORK_CHANGED');
  await expect(twice.page.goto('/')).rejects.toThrow('ERR_NETWORK_CHANGED');
  expect(twice.calls()).toBe(2);
  const other = failing('net::ERR_CONNECTION_REFUSED');
  await expect(other.page.goto('/')).rejects.toThrow('ERR_CONNECTION_REFUSED');
  expect(other.calls()).toBe(1);
  takeNetworkChanges();
});

test('an uncaught error is caught', async ({ page }) => {
  await plant(page, 'throw', '<!doctype html><title>throw</title><script>throw new Error("planted page error");</script>');
  await caught(takeConsoleErrors, 'uncaught: planted page error');
  await policyFault('throw', 'no content-security-policy header');
});

test('a document without a policy is caught', async ({ page }) => {
  await plant(page, 'no-policy', '<!doctype html><title>no policy</title>');
  await policyFault('no-policy', 'no content-security-policy header');
});

test('a policy that allows an unsafe source is caught', async ({ page }) => {
  await plant(page, 'unsafe', '<!doctype html><title>unsafe</title>', {
    'Content-Security-Policy': "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval'",
  });
  const faults = await takePolicyFaults();
  expect(faults).toHaveLength(2);
  expect(faults[0]).toContain("/__planted/unsafe: its content-security-policy allows 'unsafe-inline'");
  expect(faults[1]).toContain("/__planted/unsafe: its content-security-policy allows 'unsafe-eval'");
});

test('a strict policy passes', async ({ page }) => {
  await plant(page, 'strict', '<!doctype html><title>strict</title>', { 'Content-Security-Policy': STRICT });
  expect(await takePolicyFaults()).toEqual([]);
});

/** Answers `/__planted/<name>` with a plain-text 404. */
async function plantMissing(page: Page, name: string): Promise<void> {
  await page.route(`**/__planted/${name}`, (route) =>
    route.fulfill({
      status: 404,
      contentType: 'text/plain',
      headers: { 'Content-Security-Policy': STRICT },
      body: 'Not Found\n',
    }),
  );
}

test('an expected error answer is not a console error', async ({ page }) => {
  await plantMissing(page, 'expected');
  await gotoExpecting(page, '/__planted/expected', 404);
  // Chromium reported the answer and the guard dropped it: nothing is left
  // of the declaration, and nothing reached the errors.
  await expect.poll(pendingAnswers).toBe(0);
  expect(takeConsoleErrors()).toEqual([]);
});

test('an unexpected error answer is still caught', async ({ page }) => {
  await plantMissing(page, 'expected');
  await plantMissing(page, 'unexpected');
  await gotoExpecting(page, '/__planted/expected', 404);
  await page.goto('/__planted/unexpected');
  const seen = await caught(takeConsoleErrors, 'status of 404');
  expect(seen.join('\n')).toContain('__planted/unexpected');
  expect(seen.join('\n')).not.toContain('__planted/expected:');
});

/**
 * The region faults of `page`, which is then closed: the guard counts every
 * page still open when a test ends, and would catch the planted one again.
 */
async function regionFaultsOf(page: Page): Promise<string[]> {
  await checkRegions(page);
  await page.close();
  return takeRegionFaults();
}

/** A page of the layout `app` with the regions `names`, one empty element each. */
function withRegions(names: string[]): string {
  const regions = names.map((name) => `<div data-region="${name}"></div>`).join('');
  return `<!doctype html><title>regions</title><meta name="tessera-layout" content="app-guest">${regions}`;
}

test('a page with the layout whose region is missing is caught', async ({ page }) => {
  await plant(page, 'no-main', withRegions(['header', 'nav', 'aside', 'footer']), { 'Content-Security-Policy': STRICT });
  const faults = await regionFaultsOf(page);
  expect(faults).toHaveLength(1);
  expect(faults[0]).toContain('/__planted/no-main: the region `main` is missing');
});

test('a region that is there twice is caught', async ({ page }) => {
  await plant(page, 'two-mains', withRegions(['header', 'nav', 'aside', 'footer', 'main', 'main']), { 'Content-Security-Policy': STRICT });
  const faults = await regionFaultsOf(page);
  expect(faults).toHaveLength(1);
  expect(faults[0]).toContain('/__planted/two-mains: the region `main` is there 2 times');
});

test('a region the layout does not name is caught', async ({ page }) => {
  await plant(page, 'sidebar', withRegions(['header', 'nav', 'aside', 'footer', 'main', 'sidebar']), { 'Content-Security-Policy': STRICT });
  const faults = await regionFaultsOf(page);
  expect(faults).toHaveLength(1);
  expect(faults[0]).toContain('/__planted/sidebar: `sidebar` is not a region of the layout');
});

test('regions with no layout named are caught, and a page without either is not counted', async ({ page }) => {
  const bare = '<!doctype html><title>bare</title>';
  await plant(page, 'bare', `${bare}<main></main>`, { 'Content-Security-Policy': STRICT });
  await checkRegions(page);
  expect(takeRegionFaults()).toEqual([]);
  await plant(page, 'unnamed', `${bare}<main data-region="main"></main>`, { 'Content-Security-Policy': STRICT });
  const faults = await regionFaultsOf(page);
  expect(faults).toHaveLength(1);
  expect(faults[0]).toContain('/__planted/unnamed: it has regions and names no layout');
});

test('every spec takes test from the guard', () => {
  const root = path.resolve(__dirname, '..');
  // Files only: a baseline's directory is named after its spec file.
  const specs = ['functional'].flatMap((dir) =>
    readdirSync(path.join(root, dir), { recursive: true, encoding: 'utf8' })
      .map((file) => path.join(dir, file))
      .filter((file) => file.endsWith('.spec.ts') && statSync(path.join(root, file)).isFile()),
  );
  expect(specs.length).toBeGreaterThan(1);
  const around = specs.filter((spec) => /from\s+['"]@playwright\/test['"]/.test(readFileSync(path.join(root, spec), 'utf8')));
  expect(around, 'these specs import from @playwright/test, around the guard').toEqual([]);
});
