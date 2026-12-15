// The `Note` crud's edit form. This page is the app's: `ignibyte make:crud` wrote it once.

import { FormView } from '@/components/ui/form-view';
import { fields, labels, path } from '@/crud/note';
import type { FormProps } from '@/crud/note';
import AppLayout from '@/layouts/app-layout';

export default function Edit({ row, version, stale }: FormProps) {
    const page = row ? `${path}/${row.id}` : path;

    return (
        <AppLayout title={labels.edit}>
            <FormView
                fields={fields}
                action={page}
                method="put"
                row={row}
                version={version}
                stale={stale}
                submit={labels.save}
                cancel={page}
            />
        </AppLayout>
    );
}
