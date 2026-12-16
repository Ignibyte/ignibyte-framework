// The scenario `send-digest` of `product/capabilities/send-digest.toml`. This file is the app's: it was
// written once. Write what each step does in place of `unwritten`; the names are the model's.
// A step is `async ({ page }) => { … }`, with Playwright's `page`. `../app` signs users in and runs commands, and
// `../guard` expects an error's answer.

import { scenario, unwritten } from '../scenario';

scenario('send-digest/send-digest', {
    starts: ['a user has an open task', unwritten],
    steps: [['run digests:send', unwritten]],
    outcome: ['the user has a mail naming the task', unwritten],
});
