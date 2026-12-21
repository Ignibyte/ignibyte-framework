// The scenario `who-is-late` of `product/capabilities/see-team-overview.toml`. This file is the app's: it was
// written once. The names are the model's.

import { expect } from '@playwright/test';

import { openOverview } from '../pages';
import { scenario } from '../scenario';

scenario('see-team-overview/who-is-late', {
    starts: [
        '/overview',
        async ({ page }) => {
            await openOverview(page);
            await expect(page.getByRole('heading', { level: 1, name: 'Team overview' })).toBeVisible();
        },
    ],
    steps: [
        [
            'look down the members',
            async ({ page }) => {
                await expect(page.getByRole('row')).toHaveCount(4);
            },
        ],
    ],
    outcome: [
        'Grace Okafor is late, and Ada Moreno is on time',
        async ({ page }) => {
            await expect(page.getByRole('row', { name: 'Grace Okafor' })).toContainText('Late');
            await expect(page.getByRole('row', { name: 'Ada Moreno' })).toContainText('On time');
        },
    ],
});
