/**
 * The page census: the trial's surface (`trial/surface.jsonl`, which the
 * gate's `surface` lane holds to the app) against the suite's page kinds.
 * A page the app has and no kind shows is neither audited nor drawn.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import type { Page } from './guard';
import { KINDS } from './pages';

/** A line of the surface. */
interface Line {
  kind: string;
  name?: string;
}

/** The names of the trial's pages, as its surface lists them. */
export function surfacePages(): string[] {
  const text = readFileSync(join(__dirname, '..', '..', 'trial', 'surface.jsonl'), 'utf8');
  return text
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line) as Line)
    .flatMap((line) => (line.kind === 'page' && line.name ? [line.name] : []));
}

/** One line for each of `pages` that no kind shows, and each kind that names no page. */
export function uncounted(pages: readonly string[]): string[] {
  const shown = new Set(KINDS.map((kind) => kind.shows));
  const lines = pages
    .filter((name) => !shown.has(name))
    .map((name) => `the page ${name} has no kind in tests/browser/pages.ts: it is neither audited nor drawn`);
  for (const kind of KINDS) {
    if (!pages.includes(kind.shows)) {
      lines.push(`the kind ${kind.name} names ${kind.shows}, which is not a page of the surface`);
    }
  }
  return lines;
}

/** The page that is open on `page`, which its `main` names; none for one that names none. */
export async function viewOf(page: Page): Promise<string | null> {
  return page.locator('[data-view]').first().getAttribute('data-view');
}
