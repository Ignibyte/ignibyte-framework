/**
 * Draws one side of a likeness, alone: `/draft/<Name>` is the draft, and
 * `/page/<Name>` the page made from it. Inertia is given the page object a
 * server would send a guest, so nothing is asked of the app.
 *
 * `ignibyte vibe likeness` writes this file afresh on every run.
 */

import './draw.css';

import type { ComponentType } from 'react';

import { createInertiaApp } from '@inertiajs/react';

type Drawn = { default: ComponentType };

const drafts = import.meta.glob<Drawn>('./drafts/*.tsx');
const pages = import.meta.glob<Drawn>('../../resources/js/pages/*.tsx');

const [, side = '', name = ''] = window.location.pathname.split('/');

void createInertiaApp({
    page: {
        component: name,
        props: {
            name: 'Likeness',
            status: null,
            nav: [],
            modules: [],
            pages: [],
            auth: { user: null },
            errors: {},
        },
        url: window.location.pathname,
        version: null,
        flash: {},
        rememberedState: {},
        rescuedProps: [],
    },
    resolve: async () => {
        const load = side === 'draft' ? drafts[`./drafts/${name}.tsx`] : pages[`../../resources/js/pages/${name}.tsx`];
        if (!load) {
            throw new Error(`there is no ${side} ${name}`);
        }

        return (await load()).default;
    },
});
