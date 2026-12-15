import path from 'node:path';

import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite-plus';

/** Both sides of every likeness, in one script and one stylesheet. */
const app = path.resolve(import.meta.dirname, '../..');

export default defineConfig({
    root: app,
    publicDir: false,
    logLevel: 'warn',
    resolve: { alias: { '@': path.join(app, 'resources/js') } },
    plugins: [react(), tailwindcss()],
    build: {
        outDir: path.join(import.meta.dirname, 'built'),
        emptyOutDir: true,
        rollupOptions: {
            input: path.join(import.meta.dirname, 'draw.ts'),
            output: { entryFileNames: 'draw.js', assetFileNames: 'draw[extname]' },
        },
    },
});
