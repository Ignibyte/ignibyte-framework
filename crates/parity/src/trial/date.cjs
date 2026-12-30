// Node's `Date`, behind the host's by PARITY_BEHIND_MS. Timers and `performance` are not touched.
'use strict';
const behind = Number(process.env.PARITY_BEHIND_MS);
if (!Number.isSafeInteger(behind)) {
    throw new Error('PARITY_BEHIND_MS says no distance');
}
const Host = Date;
const now = () => Host.now() - behind;
globalThis.Date = new Proxy(Host, {
    construct: (target, given, as) => Reflect.construct(target, given.length ? given : [now()], as),
    apply: () => new Host(now()).toString(),
    get: (target, name) => (name === 'now' ? now : Reflect.get(target, name)),
});
