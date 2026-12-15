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
  component?: string;
}

/** The components of the trial's pages, as its surface lists them. */
export function surfacePages(): string[] {
  const text = readFileSync(join(__dirname, '..', '..', 'trial', 'surface.jsonl'), 'utf8');
  return text
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line) as Line)
    .flatMap((line) => (line.kind === 'page' && line.component ? [line.component] : []));
}

/** One line for each of `pages` that no kind shows, and each kind that names no page. */
export function uncounted(pages: readonly string[]): string[] {
  const shown = new Set(KINDS.map((kind) => kind.component));
  const lines = pages
    .filter((component) => !shown.has(component))
    .map((component) => `the page ${component} has no kind in tests/browser/pages.ts: it is neither audited nor drawn`);
  for (const kind of KINDS) {
    if (!pages.includes(kind.component)) {
      lines.push(`the kind ${kind.name} names ${kind.component}, which is not a page of the surface`);
    }
  }
  return lines;
}

/** The component Inertia has on the page now, as the guard's script heard it named. */
export async function componentOf(page: Page): Promise<string | undefined> {
  return page.evaluate(() => (window as { ignibyteComponent?: string }).ignibyteComponent);
}
