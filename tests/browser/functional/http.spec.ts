/**
 * How a request is answered by its method: HEAD as GET with no body, a method that an
 * address has not by 405 and the ones it has, and `ServerTiming` on what a route of the
 * web group answered and on nothing else.
 */

import { createUser, signIn } from '../account';
import { expect, test } from '../guard';

/** The headers that say what an answer is. The rest change with each one. */
const SAID = ['content-type', 'cache-control', 'location', 'allow', 'content-security-policy'];

test('HEAD is answered as GET, with no body', async ({ page }) => {
  await signIn(page, createUser('Ed', 'editor'));
  for (const [address, status] of [
    ['/account', 200],
    ['/announcements', 200],
    ['/sign-in', 302],
    ['/staff', 403],
    ['/tasks/999999', 404],
    ['/no-such-page', 404],
    ['/api/v1/notices', 200],
  ] as const) {
    const [get, head] = [
      await page.request.get(address, { maxRedirects: 0 }),
      await page.request.head(address, { maxRedirects: 0 }),
    ];
    expect([get.status(), head.status()], address).toEqual([status, status]);
    expect((await head.body()).length, address).toBe(0);
    for (const name of SAID) {
      // A policy names a nonce of its own answer.
      const [one, other] = [get, head].map((answer) => answer.headers()[name]?.replace(/nonce-[^']+/g, 'nonce'));
      expect(other, `${name} of ${address}`).toBe(one);
    }
  }
});

test('an address that has no page for turning a member off says what it takes', async ({ page }) => {
  await signIn(page, createUser('Ada', 'admin'));
  for (const method of ['GET', 'HEAD']) {
    const answer = await page.request.fetch('/staff/1/off', { method, maxRedirects: 0 });
    expect(answer.status()).toBe(405);
    expect(answer.headers()['allow']).toBe('PUT');
  }
});

test('the time an answer took is told of what the web routes answer, and of nothing else', async ({ page }) => {
  for (const address of ['/sign-in', '/staff', '/no-such-page']) {
    const answer = await page.request.get(address, { maxRedirects: 0 });
    expect(answer.headers()['server-timing'], address).toMatch(/^app;dur=\d+$/);
  }
  for (const address of ['/up', '/tessera/tessera.js', '/api/v1/notices', '/feeds/notices.xml']) {
    const answer = await page.request.get(address, { maxRedirects: 0 });
    expect(answer.status(), address).toBe(200);
    expect(answer.headers()['server-timing'], address).toBeUndefined();
  }
});
