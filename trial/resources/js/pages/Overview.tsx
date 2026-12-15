// The `Overview` page. This page is the app's: `ignibyte make:page` wrote it once, from its draft.

import { Link } from '@inertiajs/react';
import { WeekBars } from '@/components/app/week-bars';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { Grid } from '@/components/ui/grid';
import { Heading } from '@/components/ui/heading';
import { List, ListItem } from '@/components/ui/list';
import { Row } from '@/components/ui/row';
import { Stack } from '@/components/ui/stack';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Text } from '@/components/ui/text';
import AppLayout from '@/layouts/app-layout';

type Member = { id: number; name: string; role: string; open: number; late: boolean };

const stats = [
    { label: 'Open tasks', value: '24', change: '3 more than last week' },
    { label: 'Done this week', value: '17', change: '5 more than last week' },
    { label: 'Late', value: '2', change: 'the same as last week' },
];

const members: Member[] = [
    { id: 1, name: 'Ada Moreno', role: 'Editor', open: 9, late: false },
    { id: 2, name: 'Grace Okafor', role: 'Author', open: 11, late: true },
    { id: 3, name: 'Alan Reyes', role: 'Reviewer', open: 4, late: false },
];

const days = [4, 7, 5, 9, 6, 2, 1];

export default function Overview() {
    return (
        <AppLayout
            title="Team overview"
            about="What the team has in hand this week."
            width="wide"
            actions={
                <Row gap="sm" align="start">
                    <Button asChild variant="outline">
                        <Link href="/tasks">See all tasks</Link>
                    </Button>
                    <Button asChild>
                        <Link href="/tasks/create">New task</Link>
                    </Button>
                </Row>
            }
        >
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
            <Card>
                <CardHeader>
                    <Heading level={2} size="sm">
                        Who has what
                    </Heading>
                    <CardDescription>Open tasks for each member.</CardDescription>
                    <CardAction>
                        <Badge variant="secondary">This week</Badge>
                    </CardAction>
                </CardHeader>
                <CardContent>
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead>Member</TableHead>
                                <TableHead>Role</TableHead>
                                <TableHead align="right">Open</TableHead>
                                <TableHead>Standing</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {members.map((member) => (
                                <TableRow key={member.id}>
                                    <TableCell>
                                        <Text inline strong>
                                            {member.name}
                                        </Text>
                                    </TableCell>
                                    <TableCell>
                                        <Text inline tone="muted">
                                            {member.role}
                                        </Text>
                                    </TableCell>
                                    <TableCell align="right">{member.open}</TableCell>
                                    <TableCell>
                                        {member.late ? (
                                            <Badge variant="destructive">Late</Badge>
                                        ) : (
                                            <Badge variant="secondary">On time</Badge>
                                        )}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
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
        </AppLayout>
    );
}
