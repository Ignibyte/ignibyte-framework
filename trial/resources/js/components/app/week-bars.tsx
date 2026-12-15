// The `WeekBars` component, from the draft of the page `Overview`. This file is the app's: `ignibyte make:page` wrote it once.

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

export { WeekBars };
