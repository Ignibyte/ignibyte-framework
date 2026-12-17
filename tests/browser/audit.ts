/**
 * The accessibility audit's parts (the `audit` project), adapted from
 * rustal-nextgen's.
 *
 * The rules engine is `@axe-core/playwright`, pinned in `package.json` and
 * loaded from `node_modules`, run with WCAG 2.1 A and AA. No rule is
 * disabled and no element excluded: a scan is `withTags(WCAG_TAGS)` and
 * nothing else. Playwright injects the engine through `evaluate`, which the
 * app's content security policy does not govern, so the pages need no
 * script source of their own for it.
 */

import Engine from '@axe-core/playwright';
import type { Page } from './guard';

/** The WCAG 2.1 A and AA rule tags the engine runs. */
export const WCAG_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'];

/** What the engine measured for one element of a contrast check. */
interface ContrastData {
  fgColor?: string;
  bgColor?: string;
  contrastRatio?: number;
  expectedContrastRatio?: string;
}

/** One violation the engine found, as the audit reports it. */
export interface Violation {
  id: string;
  help: string;
  nodes: { target: unknown[]; any?: { data?: unknown }[] }[];
}

/**
 * Runs the WCAG 2.1 A and AA rules over the page once it is still: a color on
 * its way to another is neither, and the one it ends on is what a user reads.
 * A contrast the engine could not measure is a violation too: a check that did
 * not run is not a pass.
 */
export async function scan(page: Page): Promise<Violation[]> {
  await page.evaluate(async () => {
    // One that goes on for good, as a skeleton's does, has no end to wait for.
    const ending = document.getAnimations()
      .filter((animation) => Number.isFinite(animation.effect?.getComputedTiming().endTime));
    await Promise.allSettled(ending.map((animation) => animation.finished));
  });
  const results = await new Engine({ page }).withTags(WCAG_TAGS).analyze();
  return [...results.violations, ...results.incomplete.filter((check) => check.id === 'color-contrast')];
}

/**
 * One line per offending element: the page, the rule and the element, and
 * for a contrast failure the two colors and the ratio the engine measured,
 * which is what a fix needs.
 */
export function report(label: string, violations: readonly Violation[]): string[] {
  return violations.flatMap((violation) =>
    violation.nodes.map((node) => {
      const data = (node.any ?? [])
        .map((check) => check.data)
        .find((found): found is ContrastData => typeof found === 'object' && found !== null && 'fgColor' in found);
      const measured =
        data === undefined
          ? ''
          : ` (${data.fgColor} on ${data.bgColor}: ${data.contrastRatio}, needs ${data.expectedContrastRatio})`;
      return `${label}: [${violation.id}] ${violation.help}: ${node.target.join(' ')}${measured}`;
    }),
  );
}
