// The `OpenTasks` page. This page is the app's: `ignibyte make:list` wrote it once.

import { ListView } from '@/components/ui/list-view';
import AppLayout from '@/layouts/app-layout';
import { empty, fields, filters, item, path } from '@/lists/open_tasks';
import type { Props } from '@/lists/open_tasks';

export default function OpenTasks({ rows, search, filters: values }: Props) {
    return (
        <AppLayout title="Open tasks">
            <ListView
                fields={fields}
                rows={rows}
                path={path}
                item={item}
                search={search}
                filters={filters}
                values={values}
                empty={empty}
            />
        </AppLayout>
    );
}
