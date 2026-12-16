import { Link } from '@inertiajs/react';
import { CircleCheck, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Callout } from '@/components/app/callout';

interface Plan {
    name: string;
    cents: number;
}

const plans: Plan[] = [
    { name: 'Small', cents: 900 },
    { name: 'Large', cents: 2900 },
];

const money = (cents: number) => `$${(cents / 100).toFixed(2)}`;

const unused = 'nothing reads this';

// The button that counts.
const Counter = ({ from }: { from: number }) => {
    const [count, setCount] = useState(from);
    return (
        <div className="rounded-full bg-gradient-to-r from-pink-500 to-violet-500 p-4">
            <Dot />
            <span onClick={() => setCount(count + 1)}>{money(count)}</span>
        </div>
    );
};

function Dot() {
    return <i className="size-2 rounded-full bg-lime-400" />;
}

const Everything = () => {
    const cheapest = plans[0];

    return (
        <div className="p-10">
            <h1>Everything</h1>
            <p>One of each part a rule takes.</p>
            <section className="flex flex-col gap-2 md:flex-row md:items-center md:justify-end">
                <button className="rounded bg-black px-4 py-2 text-white">Save</button>
                <button type="submit" disabled className="rounded border px-3 py-1 text-xs">
                    Small
                </button>
                <button className="rounded bg-gray-100 px-4 py-2">Second</button>
                <button className="bg-red-600 px-4 py-2 text-white">Remove</button>
                <button>Quiet</button>
            </section>
            <div className="space-y-2">
                <h2 className="text-2xl font-bold">A large heading</h2>
                <h3>A heading under it</h3>
                <h5 className="text-sm">A small one</h5>
                <p className="text-center text-lg font-semibold italic">A strong line in the middle.</p>
                <p className="text-right text-xs text-red-600">A warning at the end.</p>
                <p>
                    Words with <b>weight</b>, <em>stress</em>, <code>code</code> and{' '}
                    <span className="text-gray-400">a quiet part</span>, from {money(cheapest.cents)}.
                </p>
                <div>A line in a div.</div>
                words alone
            </div>
            <div role="alert" className="rounded border border-red-200 bg-red-50 p-4 text-red-700">
                <strong>It failed</strong>
                <p>Try it again.</p>
            </div>
            <div role="alert">Only a line.</div>
            <div className="grid grid-cols-2 gap-8">
                {plans.map((plan) => (
                    <article key={plan.name} className="rounded-lg shadow p-4">
                        <h3 className="text-lg">{plan.name}</h3>
                        <p className="text-gray-500">{money(plan.cents)} a month</p>
                        {plan.cents > 1000 && <span className="rounded-full border px-2">Best</span>}
                        <Link href={`/plans/${plan.name}`} className="font-medium underline">
                            Choose it
                        </Link>
                    </article>
                ))}
            </div>
            <div className="rounded border">
                <p>A box with no heading.</p>
            </div>
            <ul className="list-disc space-y-6">
                <li>One</li>
                <li className="font-bold">Two</li>
                {plans.map((plan) => (
                    <li key={plan.name}>{plan.name}</li>
                ))}
            </ul>
            <ol className="list-decimal">
                <li>First</li>
            </ol>
            <ul className="divide-y rounded border">
                <li className="flex justify-between py-2">
                    <span>Left</span>
                    <a href="/right">Right</a>
                </li>
            </ul>
            <div className="max-w-sm space-y-4">
                <div>
                    <label htmlFor="email">Email</label>
                    <input id="email" type="email" placeholder="you@example.com" required />
                </div>
                <label>
                    Full name
                    <input value="Ada" />
                </label>
                <div className="flex gap-2">
                    <input id="news" type="checkbox" checked />
                    <label htmlFor="news">Send me news</label>
                </div>
                <div>
                    <label>Plan</label>
                    <select name="plan">
                        {plans.map((plan) => (
                            <option key={plan.name} value={plan.name}>
                                {plan.name}
                            </option>
                        ))}
                    </select>
                </div>
                <div>
                    <label>Why</label>
                    <textarea rows={4} />
                </div>
                <input aria-label="Search" type="search" />
            </div>
            <table>
                <caption>Each plan</caption>
                <thead>
                    <tr>
                        <th scope="col">Plan</th>
                        <th className="text-right">Price</th>
                    </tr>
                </thead>
                <tbody>
                    <tr>
                        <td className="font-bold">Small</td>
                        <td className="text-right text-gray-500">$9.00</td>
                    </tr>
                    <tr>
                        <td colSpan={2}></td>
                    </tr>
                </tbody>
            </table>
            <p>
                <CircleCheck className="size-4" /> Paid
            </p>
            <Trash2 size={16} aria-hidden="true" />
            <button className="flex items-center gap-2 rounded bg-black px-4 py-2 text-white">
                <Trash2 size={16} /> Delete it
            </button>
            <button className="rounded border p-2" aria-label="Delete it">
                <Trash2 size={16} />
            </button>
            <Link href="/plans" className="inline-flex rounded border px-4 py-2">
                Next <CircleCheck size={16} />
            </Link>
            <hr />
            <Counter from={3} />
            <Callout className="mt-4">
                <p>What a component of the app's holds is rebuilt too.</p>
            </Callout>
        </div>
    );
};

export default Everything;
