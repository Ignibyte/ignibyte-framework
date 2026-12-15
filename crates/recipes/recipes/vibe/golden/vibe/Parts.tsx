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

export default function Parts() {
    return (
        <main className="mx-auto max-w-3xl space-y-6 p-8">
            <h1 className="text-2xl font-semibold">Parts</h1>
            <p className="text-gray-500">Say what the page is for.</p>
            <div className="grid gap-4 md:grid-cols-2">
                {parts.map((part) => (
                    <div key={part.name} className="rounded-xl border bg-white p-6 shadow-sm">
                        <h2 className="font-semibold">{part.name}</h2>
                        <p className="text-sm text-gray-500">{part.about}</p>
                    </div>
                ))}
            </div>
        </main>
    );
}
