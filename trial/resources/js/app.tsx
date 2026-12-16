import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

// The nonce of the response's content security policy, which Laravel puts on
// the scripts `vite(...)` emits: Inertia gives it to the elements it injects,
// such as the progress bar's stylesheet, so the strict policy allows them.
const nonce = document.querySelector<HTMLScriptElement>('script[nonce]')?.nonce || undefined;

void createInertiaApp({
    nonce,
    serverHead: true,
    progress: {
        color: 'var(--primary)',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
