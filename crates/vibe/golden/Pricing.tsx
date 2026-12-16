import { Mail } from 'lucide-react';

const plans = [
    { name: 'Starter', price: 0, blurb: 'For one person trying it out.', features: ['1 project', '100 tasks', 'Email help'] },
    { name: 'Team', price: 12, blurb: 'For a small team that ships.', features: ['Unlimited projects', 'Unlimited tasks', 'Chat help'], popular: true },
    { name: 'Company', price: 48, blurb: 'For many teams together.', features: ['Single sign-on', 'Audit log', 'A person to call'] },
];
const questions = [
    { q: 'Can I change plans later?', a: 'Yes, at any time. You pay the difference for the days that are left.' },
    { q: 'Is there a contract?', a: 'No. You pay by the month and can stop when you like.' },
];

export default function Pricing() {
    return (
        <div className="min-h-screen bg-gradient-to-b from-white to-slate-50">
            <div className="mx-auto max-w-6xl px-6 py-16">
                <div className="text-center">
                    <h1 className="text-5xl font-extrabold tracking-tight text-slate-900">Simple pricing</h1>
                    <p className="mx-auto mt-4 max-w-2xl text-lg text-slate-600">
                        Start for nothing and pay when your team grows. Every plan has every feature that matters.
                    </p>
                </div>
                <div className="mt-12 grid grid-cols-1 gap-8 md:grid-cols-3">
                    {plans.map((plan) => (
                        <div key={plan.name} className="rounded-2xl border border-slate-200 bg-white p-8 shadow-sm">
                            <div className="flex items-center justify-between">
                                <h2 className="text-xl font-semibold">{plan.name}</h2>
                                {plan.popular && (
                                    <span className="rounded-full bg-indigo-100 px-3 py-1 text-xs font-medium text-indigo-700">Popular</span>
                                )}
                            </div>
                            <p className="mt-2 text-sm text-slate-500">{plan.blurb}</p>
                            <p className="mt-6 text-4xl font-bold">${plan.price}</p>
                            <ul className="mt-6 space-y-3 text-sm">
                                {plan.features.map((feature) => (
                                    <li key={feature}>{feature}</li>
                                ))}
                            </ul>
                            <a href="/sign-in" className="mt-8 block w-full rounded-lg bg-indigo-600 py-2 text-center text-sm font-semibold text-white">
                                Choose {plan.name}
                            </a>
                        </div>
                    ))}
                </div>
                <h2 className="mt-16 text-2xl font-bold">Questions</h2>
                <div className="mt-6 space-y-6">
                    {questions.map((item) => (
                        <div key={item.q}>
                            <h3 className="font-semibold">{item.q}</h3>
                            <p className="mt-1 text-slate-600">{item.a}</p>
                        </div>
                    ))}
                </div>
                <div className="mt-12 rounded-xl bg-indigo-50 p-6">
                    <label htmlFor="mail" className="block text-sm font-medium">Tell me when prices change</label>
                    <div className="mt-2 flex gap-2">
                        <input id="mail" type="email" placeholder="you@example.com" className="w-full rounded-md border border-slate-300 px-3 py-2 text-sm" />
                        <button className="flex items-center gap-2 rounded-md bg-slate-900 px-4 py-2 text-sm text-white">
                            <Mail size={16} />
                            Subscribe
                        </button>
                    </div>
                </div>
            </div>
        </div>
    );
}
