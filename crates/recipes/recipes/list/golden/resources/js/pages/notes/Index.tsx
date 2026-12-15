// The `Note` crud's list. This page is the app's: `ignibyte make:crud` wrote it once.

import { Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { ListView } from '@/components/ui/list-view';
import { fields, labels, path } from '@/crud/note';
import type { IndexProps } from '@/crud/note';
import AppLayout from '@/layouts/app-layout';

export default function Index({ rows, search }: IndexProps) {
    return (
        <AppLayout
            title={labels.list}
            actions={
                <Button asChild>
                    <Link href={`${path}/create`}>{labels.create}</Link>
                </Button>
            }
        >
            <ListView fields={fields} rows={rows} path={path} search={search} empty={labels.empty} />
        </AppLayout>
    );
}
