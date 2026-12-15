// The scenario `from-the-list` of `product/capabilities/finish-task.toml`. This file is the app's: it was
// written once. Write what each step does in place of `unwritten`; the names are the model's.

import { scenario, unwritten } from '../scenario';

scenario('finish-task/from-the-list', {
    starts: ['/tasks', unwritten],
    steps: [
        ['open the task "Call home"', unwritten],
        ['delete it', unwritten],
    ],
    outcome: ['the task is no longer listed', unwritten],
});
