// The `Callout` component. This file is the app's: `ignibyte make:component` wrote it once.

import type { ReactNode } from 'react';

interface Props {
    /** What stands in it. */
    children: ReactNode;
}

/** A short note set apart from the text around it. */
function Callout({ children }: Props) {
    return (
        <div data-slot="callout" className="grid gap-2">
            {children}
        </div>
    );
}

export { Callout };
