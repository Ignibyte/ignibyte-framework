// The probe `looks`: says whether what `writes` leaves is there. It holds in either case, for
// what it asks is only that it could look. It is no case of the trial's.

import { addUser, submitSignIn } from './app';
import { test } from './guard';
import { listed } from './pages';

test('looks', async ({ page, context }) => {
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
    const had = addUser(user).status !== 0;
    await submitSignIn(page, user.email, user.password);
    await page.waitForURL(/\/account$/);
    await page.goto('/notes');
    const rows = await listed(page);
    console.log(`PARITY ${JSON.stringify({ user: had, notes: rows.length, elsewhere: elsewhere.length })}`);
});
