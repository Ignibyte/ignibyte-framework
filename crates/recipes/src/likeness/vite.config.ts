import path from 'node:path';

import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite-plus';

/** The stylesheet every draft is drawn with: the app's own, with the classes they have. */
export default defineConfig({
    root: path.resolve(import.meta.dirname, '../..'),
    publicDir: false,
    logLevel: 'warn',
    plugins: [tailwindcss()],
    build: {
        outDir: path.join(import.meta.dirname, 'built'),
        emptyOutDir: true,
        rollupOptions: {
            input: path.join(import.meta.dirname, 'draw.css'),
            output: { assetFileNames: 'draw[extname]' },
        },
    },
});
