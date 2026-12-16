// The `OverviewPart2` component, from the draft of the page `Overview`. This file is the app's: `ignibyte make:page` wrote it once.

import { Link } from '@inertiajs/react';
import { Text } from '@/components/ui/text';

/** A part of the page `Overview`. */
function OverviewPart2() {
    return (
        <Text size="sm" tone="muted">
            Figures are from{' '}
            <Text inline strong>
                Sunday night
            </Text>
            .{' '}
            <Text inline tone="link">
                <Link href="/open-tasks">See what is open now</Link>
            </Text>
        </Text>
    );
}

export { OverviewPart2 };
