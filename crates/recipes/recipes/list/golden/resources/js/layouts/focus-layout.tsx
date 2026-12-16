// The `Focus` layout. This file is the app's: `ignibyte make:layout` wrote it once.

import { Head } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { PageHeader } from '@/components/ui/page-header';
import { region } from '@/layouts/focus-layout.regions';

interface Props {
    /** The page's title: the document's, and the page's heading. */
    title: string;
    /** The `header` region. */
    header: ReactNode;
    /** The `aside` region. */
    aside?: ReactNode;
    /** The `main` region. */
    children: ReactNode;
}

/** A page with one thing to do, and no nav. */
export default function FocusLayout({ title, header, aside, children }: Props) {
    return (
        <div data-layout="focus" className="flex min-h-screen flex-col bg-background text-foreground">
            <Head title={title} />
            <header data-region={region('header')} className="px-6 py-3">
                {header}
            </header>
            <main data-region={region('main')} className="flex w-full max-w-3xl flex-1 flex-col gap-6 px-6 py-8">
                <PageHeader title={title} />
                {children}
            </main>
            {aside ? (
                <aside data-region={region('aside')} className="px-6 py-3 empty:hidden">
                    {aside}
                </aside>
            ) : null}
        </div>
    );
}
