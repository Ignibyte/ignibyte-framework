// One row of the `Task` crud. This page is the app's: `ignibyte make:crud` wrote it once.

import { DetailActions, DetailView } from '@/components/ui/detail-view';
import { fields, labels, path } from '@/crud/task';
import type { ShowProps } from '@/crud/task';
import AppLayout from '@/layouts/app-layout';

export default function Show({ row }: ShowProps) {
    const page = `${path}/${row.id}`;

    return (
        <AppLayout title={labels.one} actions={<DetailActions edit={`${page}/edit`} destroy={page} />}>
            <DetailView fields={fields} row={row} />
        </AppLayout>
    );
}
