// The `OverviewDoneEachDay` component, from the draft of the page `Overview`. This file is the app's: `ignibyte make:page` wrote it once.

import { WeekBars } from '@/components/app/week-bars';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { Grid } from '@/components/ui/grid';
import { Heading } from '@/components/ui/heading';
import { List, ListItem } from '@/components/ui/list';
import { Row } from '@/components/ui/row';
import { Text } from '@/components/ui/text';

const days = [4, 7, 5, 9, 6, 2, 1];

/** "Done each day", on the page `Overview`. */
function OverviewDoneEachDay() {
    return (
        <Grid columns={2}>
            <Card>
                <CardHeader>
                    <Heading level={2} size="sm">
                        Done each day
                    </Heading>
                </CardHeader>
                <CardContent>
                    <WeekBars values={days} />
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <Heading level={2} size="sm">
                        Next up
                    </Heading>
                </CardHeader>
                <CardContent>
                    <List divided>
                        <ListItem>
                            <Row gap="none" justify="between">
                                <Text inline>Send the March digest</Text>
                                <Text inline size="sm" tone="muted">
                                    Monday
                                </Text>
                            </Row>
                        </ListItem>
                        <ListItem>
                            <Row gap="none" justify="between">
                                <Text inline>Count the library</Text>
                                <Text inline size="sm" tone="muted">
                                    Wednesday
                                </Text>
                            </Row>
                        </ListItem>
                    </List>
                </CardContent>
            </Card>
        </Grid>
    );
}

export { OverviewDoneEachDay };
