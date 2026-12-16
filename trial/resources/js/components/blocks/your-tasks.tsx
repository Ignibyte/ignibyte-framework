// The `YourTasks` block. This file is the app's: `ignibyte make:block` wrote it once.

import { Link } from '@inertiajs/react';

import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';

interface Props {
    /** The user's open tasks, the soonest due first. The props are what `src/blocks/your_tasks.rs` reads, `Shown`. */
    tasks: readonly { id: number; title: string }[];
}

/** What the user still has to do, the soonest due first. */
export function YourTasks({ tasks }: Props) {
    return (
        <Card compact data-slot="block-your-tasks">
            <CardHeader>
                <CardTitle>Your tasks</CardTitle>
            </CardHeader>
            <CardContent className="grid gap-2 text-sm">
                {tasks.map((task) => (
                    <Link key={task.id} href={`/tasks/${task.id}`} className="underline underline-offset-4">
                        {task.title}
                    </Link>
                ))}
            </CardContent>
        </Card>
    );
}
