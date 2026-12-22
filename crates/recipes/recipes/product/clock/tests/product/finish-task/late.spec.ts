// The scenario `late` of `product/capabilities/finish-task.toml`. This file is the app's: it was
// written once. Write what each step does in place of `unwritten`; the names are the model's.
// A step is `async ({ page }) => { … }`, with Playwright's `page`. `../app` signs users in and runs commands, and
// `../guard` expects an error's answer.

import { scenario, unwritten } from '../scenario';

scenario('finish-task/late', {
    starts: ['a task is due today', unwritten],
    steps: [['let a day go by', unwritten]],
    outcome: ['the task is late', unwritten],
});
