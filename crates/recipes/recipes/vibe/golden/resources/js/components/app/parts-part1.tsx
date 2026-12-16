// The `PartsPart1` component, from the draft of the page `Parts`. This file is the app's: `ignibyte make:page` wrote it once.

import { Card, CardDescription, CardHeader } from '@/components/ui/card';
import { Grid } from '@/components/ui/grid';
import { Heading } from '@/components/ui/heading';

// A draft of the `Parts` page. Build it as you like, with any element and any Tailwind class.
//
// - It begins with its title, an `h1`, with its actions beside it. The layout has the nav and the footer.
// - Its data is a sample, in constants above the page.
// - What moves, draws or keeps state is a component of its own, declared in this file.
//
// `ignibyte vibe check` says what cannot be rebuilt; `ignibyte make:page Parts --vibe` makes the page.
const parts = [
    { name: 'One', about: 'The first of them.' },
    { name: 'Two', about: 'The other.' },
];

/** A part of the page `Parts`. */
function PartsPart1() {
    return (
        <Grid columns={2}>
            {parts.map((part) => (
                    <Card key={part.name}>
    <CardHeader>
        <Heading level={2} size="sm">{part.name}</Heading>
        <CardDescription>{part.about}</CardDescription>
    </CardHeader>
</Card>
                ))}
        </Grid>
    );
}

export { PartsPart1 };
