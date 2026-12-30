// The probe `writes`: leaves a user and a note behind. It is no case of the trial's.

import { addUser, signIn } from './app';
import { test } from './guard';
import { createNote } from './pages';

test('writes', async ({ page, context }) => {
    const elsewhere: string[] = [];
    await context.route('**/*', async (route) => {
        if (new URL(route.request().url()).host === process.env.SCENARIO_ADDRESS) {
            await route.continue();
        } else {
            elsewhere.push('one');
            await route.abort();
        }
    });
    const user = { name: 'Left', email: 'left@example.test', password: 'left by the probe' };
    addUser(user);
    await signIn(page, user);
    await createNote(page, { title: 'Parity left', body: 'It is here for the next probe.' });
    console.log(`PARITY ${JSON.stringify({ wrote: 1, elsewhere: elsewhere.length })}`);
});
