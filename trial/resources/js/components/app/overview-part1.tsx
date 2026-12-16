// The `OverviewPart1` component, from the draft of the page `Overview`. This file is the app's: `ignibyte make:page` wrote it once.

import { Card, CardContent } from '@/components/ui/card';
import { Grid } from '@/components/ui/grid';
import { Stack } from '@/components/ui/stack';
import { Text } from '@/components/ui/text';

const stats = [
    { label: 'Open tasks', value: '24', change: '3 more than last week' },
    { label: 'Done this week', value: '17', change: '5 more than last week' },
    { label: 'Late', value: '2', change: 'the same as last week' },
];

/** A part of the page `Overview`. */
function OverviewPart1() {
    return (
        <Grid columns={3}>
            {stats.map((stat) => (
                <Card key={stat.label}>
                    <CardContent>
                        <Stack gap="sm">
                            <Text size="sm" tone="muted">
                                {stat.label}
                            </Text>
                            <Text size="xl" strong>
                                {stat.value}
                            </Text>
                            <Text size="sm" tone="muted">
                                {stat.change}
                            </Text>
                        </Stack>
                    </CardContent>
                </Card>
            ))}
        </Grid>
    );
}

export { OverviewPart1 };
