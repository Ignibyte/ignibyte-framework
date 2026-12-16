// The `OpenIncidents` block. This file is the app's: `ignibyte make:block` wrote it once.

import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';

interface Props {
    /** A line of text. The props are what `src/blocks/open_incidents.rs` reads, `Shown`. */
    says: string;
}

/** The incidents nobody has closed yet. */
export function OpenIncidents({ says }: Props) {
    return (
        <Card compact data-slot="block-open-incidents">
            <CardHeader>
                <CardTitle>Open incidents</CardTitle>
            </CardHeader>
            <CardContent className="text-sm">{says}</CardContent>
        </Card>
    );
}
