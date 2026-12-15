// The `Feedback` page. This page is the app's: `ignibyte make:form` wrote it once.

import { FormView } from '@/components/ui/form-view';
import { fields, path } from '@/forms/feedback';
import AppLayout from '@/layouts/app-layout';

export default function Feedback() {
    return (
        <AppLayout title="Feedback">
            <FormView fields={fields} action={path} method="post" submit="Send" cancel="/" />
        </AppLayout>
    );
}
