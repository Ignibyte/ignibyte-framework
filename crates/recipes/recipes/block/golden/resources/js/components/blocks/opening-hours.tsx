// The `OpeningHours` block. This file is the app's: `ignibyte make:block` wrote it once.

import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';

interface Props {
    /** A line of text. The props are what `src/blocks/opening_hours.rs` reads, `Shown`. */
    says: string;
}

/** When the place is open. */
export function OpeningHours({ says }: Props) {
    return (
        <Card compact data-slot="block-opening-hours">
            <CardHeader>
                <CardTitle>Opening hours</CardTitle>
            </CardHeader>
            <CardContent className="text-sm">{says}</CardContent>
        </Card>
    );
}
