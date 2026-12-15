// The `Note` crud's create form. This page is the app's: `ignibyte make:crud` wrote it once.

import { FormView } from '@/components/ui/form-view';
import { fields, labels, path } from '@/crud/note';
import type { FormProps } from '@/crud/note';
import AppLayout from '@/layouts/app-layout';

export default function Create({ row, version, stale, choices }: FormProps) {
    return (
        <AppLayout title={labels.create}>
            <FormView
                fields={fields}
                action={path}
                method="post"
                row={row}
                version={version}
                stale={stale}
                choices={choices}
                submit={labels.store}
                cancel={path}
            />
        </AppLayout>
    );
}
