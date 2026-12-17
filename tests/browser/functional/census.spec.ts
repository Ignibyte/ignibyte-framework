/**
 * The page census: every page of the trial's surface has a kind, and the
 * census itself names a page that has none.
 */

import { surfacePages, uncounted } from '../census';
import { expect, test } from '../guard';

test('every page of the surface has a kind, and every kind a page', () => {
  expect(uncounted(surfacePages())).toEqual([]);
});

test('the census names a page that no kind shows', () => {
  const lines = uncounted([...surfacePages(), 'invoices/index']);
  expect(lines).toEqual([
    'the page invoices/index has no kind in tests/browser/pages.ts: it is neither audited nor drawn',
  ]);
});
