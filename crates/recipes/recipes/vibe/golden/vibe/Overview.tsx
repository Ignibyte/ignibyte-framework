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

/** A bar for each day of the week. */
function WeekBars({ values }: { values: number[] }) {
    const most = Math.max(...values);

    return (
        <svg viewBox="0 0 140 48" className="h-24 w-full text-indigo-600" role="img" aria-label="Tasks done each day">
            {values.map((value, day) => (
                <rect
                    key={day}
                    x={day * 20 + 3}
                    y={48 - (value / most) * 48}
                    width="14"
                    height={(value / most) * 48}
                    rx="2"
                    fill="currentColor"
                />
            ))}
        </svg>
    );
}

export default function Overview() {
    return (
        <div className="min-h-screen bg-gray-50">
            <main className="mx-auto max-w-5xl space-y-6 p-8">
                <header className="flex items-center justify-between">
                    <div>
                        <h1 className="text-3xl font-bold text-gray-900">Team overview</h1>
                        <p className="mt-1 text-gray-500">What the team has in hand this week.</p>
                    </div>
                    <div className="flex gap-2">
                        <a href="/tasks" className="rounded-lg border border-gray-300 bg-white px-4 py-2 text-sm font-medium text-gray-700">
                            See all tasks
                        </a>
                        <a href="/tasks/create" className="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-700">
                            New task
                        </a>
                    </div>
                </header>

                <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
                    {stats.map((stat) => (
                        <div key={stat.label} className="rounded-xl border border-gray-200 bg-white p-6 shadow-sm">
                            <p className="text-sm text-gray-500">{stat.label}</p>
                            <p className="mt-2 text-3xl font-semibold">{stat.value}</p>
                            <p className="mt-1 text-sm text-gray-500">{stat.change}</p>
                        </div>
                    ))}
                </div>

                <section className="rounded-xl border border-gray-200 bg-white p-6 shadow-sm">
                    <div className="flex items-start justify-between">
                        <div>
                            <h2 className="font-semibold">Who has what</h2>
                            <p className="text-sm text-gray-500">Open tasks for each member.</p>
                        </div>
                        <span className="rounded-full bg-indigo-50 px-2 py-1 text-xs font-medium text-indigo-700">This week</span>
                    </div>
                    <table className="mt-4 w-full text-left text-sm">
                        <thead className="border-b text-gray-500">
                            <tr>
                                <th className="py-2">Member</th>
                                <th className="py-2">Role</th>
                                <th className="py-2 text-right">Open</th>
                                <th className="py-2">Standing</th>
                            </tr>
                        </thead>
                        <tbody>
                            {members.map((member) => (
                                <tr key={member.id} className="border-b last:border-0">
                                    <td className="py-3 font-medium">{member.name}</td>
                                    <td className="py-3 text-gray-500">{member.role}</td>
                                    <td className="py-3 text-right">{member.open}</td>
                                    <td className="py-3">
                                        {member.late ? (
                                            <span className="rounded-full bg-red-600 px-2 py-0.5 text-xs text-white">Late</span>
                                        ) : (
                                            <span className="rounded-full bg-green-100 px-2 py-0.5 text-xs text-green-800">On time</span>
                                        )}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </section>

                <div className="grid gap-4 md:grid-cols-2">
                    <div className="rounded-xl border bg-white p-6 shadow-sm">
                        <h2 className="font-semibold">Done each day</h2>
                        <div className="mt-4">
                            <WeekBars values={days} />
                        </div>
                    </div>
                    <div className="rounded-xl border bg-white p-6 shadow-sm">
                        <h2 className="font-semibold">Next up</h2>
                        <ul className="mt-4 divide-y">
                            <li className="flex items-center justify-between py-3">
                                <span>Send the March digest</span>
                                <span className="text-sm text-gray-500">Monday</span>
                            </li>
                            <li className="flex items-center justify-between py-3">
                                <span>Count the library</span>
                                <span className="text-sm text-gray-500">Wednesday</span>
                            </li>
                        </ul>
                    </div>
                </div>

                <p className="text-sm text-gray-500">
                    Figures are from <strong className="font-medium">Sunday night</strong>.{' '}
                    <a href="/open-tasks" className="text-indigo-600 underline">
                        See what is open now
                    </a>
                </p>
            </main>
        </div>
    );
}
