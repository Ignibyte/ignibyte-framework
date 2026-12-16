// The `OverviewWhoHasWhat` component, from the draft of the page `Overview`. This file is the app's: `ignibyte make:page` wrote it once.

import { Badge } from '@/components/ui/badge';
import { Card, CardAction, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { Heading } from '@/components/ui/heading';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Text } from '@/components/ui/text';

type Member = { id: number; name: string; role: string; open: number; late: boolean };

const members: Member[] = [
    { id: 1, name: 'Ada Moreno', role: 'Editor', open: 9, late: false },
    { id: 2, name: 'Grace Okafor', role: 'Author', open: 11, late: true },
    { id: 3, name: 'Alan Reyes', role: 'Reviewer', open: 4, late: false },
];

/** "Who has what", on the page `Overview`. */
function OverviewWhoHasWhat() {
    return (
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
    );
}

export { OverviewWhoHasWhat };
