import { useState } from 'react';

const events = [
    { who: 'Ada Moreno', what: 'closed', item: 'Order the paper', when: '2 minutes ago', kind: 'done' },
    { who: 'Grace Okafor', what: 'commented on', item: 'Print the March issue', when: '1 hour ago', kind: 'note' },
    { who: 'Alan Reyes', what: 'opened', item: 'Fix the sign on the door', when: 'Yesterday', kind: 'new' },
];

// The round picture of a person, from their initials.
function Avatar({ name }: { name: string }) {
    const initials = name.split(' ').map((part) => part[0]).join('');
    return <div className="flex size-10 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-sm font-semibold text-white">{initials}</div>;
}

// A row of choices, one of them taken.
function Filter() {
    const [taken, setTaken] = useState('All');
    return (
        <div className="inline-flex rounded-lg bg-gray-100 p-1">
            {['All', 'Done', 'Notes'].map((one) => (
                <span key={one} onClick={() => setTaken(one)} className={taken === one ? 'rounded-md bg-white px-3 py-1 text-sm shadow' : 'px-3 py-1 text-sm text-gray-600'}>
                    {one}
                </span>
            ))}
        </div>
    );
}

export default function Activity() {
    return (
        <main className="mx-auto max-w-2xl space-y-6 p-6">
            <header className="flex items-end justify-between">
                <h1 className="text-2xl font-bold">Activity</h1>
                <Filter />
            </header>
            <div role="alert" className="rounded-md border-l-4 border-yellow-400 bg-yellow-50 p-4 text-sm">
                <p className="font-medium">Two tasks are late</p>
                <p>Grace has been told about both.</p>
            </div>
            <section className="space-y-4">
                {events.map((event) => (
                    <div key={event.item} className="flex items-start gap-4 rounded-lg border border-gray-200 p-4">
                        <Avatar name={event.who} />
                        <div className="flex-1">
                            <p className="text-sm">
                                <span className="font-semibold">{event.who}</span> {event.what} <a href="/tasks" className="text-blue-600 hover:underline">{event.item}</a>
                            </p>
                            <p className="text-xs text-gray-500">{event.when}</p>
                        </div>
                        <span className="rounded bg-gray-100 px-2 py-0.5 text-xs">{event.kind}</span>
                    </div>
                ))}
            </section>
            <div className="prose">
                <h2 className="text-lg font-semibold">How this list is kept</h2>
                <p className="mt-2 leading-7 text-gray-700">
                    Each line is written when somebody changes a task, and none is ever taken away. A line older than a year is moved to the archive, where it can still be read.
                </p>
                <ul className="mt-2 list-disc pl-5 text-gray-700">
                    <li>Closing a task writes one line.</li>
                    <li>So does a comment, whoever writes it.</li>
                </ul>
            </div>
            <div className="flex justify-center">
                <button className="rounded border px-4 py-2 text-sm">Show older lines</button>
            </div>
        </main>
    );
}
