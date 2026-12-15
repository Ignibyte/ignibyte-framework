// The `Feedback` page. This page is the app's: `ignibyte make:form` wrote it once.

import { Link } from '@inertiajs/react';

import { Callout } from '@/components/app/callout';
import { FormView } from '@/components/ui/form-view';
import { fields, path } from '@/forms/feedback';
import FocusLayout from '@/layouts/focus-layout';

export default function Feedback() {
    return (
        <FocusLayout
            title="Feedback"
            header={<Link href="/">Ignibyte Trial</Link>}
            aside={<Callout>Someone reads every message.</Callout>}
        >
            <FormView fields={fields} action={path} method="post" submit="Send" cancel="/" />
        </FocusLayout>
    );
}
