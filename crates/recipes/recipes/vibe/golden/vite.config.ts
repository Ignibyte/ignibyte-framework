import tailwindcss from '@tailwindcss/vite';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

// The stylesheet is all that is built: the pages are templates, drawn by Rust.
export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'storage/**', 'target/**', 'vibe/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'public/**', 'resources/views/**', 'vibe/**'],
        // The record of the engine's release is written with two spaces, by its contract.
        overrides: [{ files: ['.ignibyte/project.json'], options: { tabWidth: 2 } }],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: 'resources/css/app.css',
            refresh: ['resources/views/**'],
            detectTls: false,
        }),
        tailwindcss(),
    ]),
    server: {
        host: 'localhost',
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
