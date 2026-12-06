import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: {
        // `resources/js/vendor` holds third-party bundles copied verbatim from the PHP app (nostr-mill).
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**', 'resources/js/vendor/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        // Backend data, not frontend source: the fixtures are byte-pinned test vectors, so never reformat them.
        // `error_page.html` is the PHP error layout byte for byte; the parity run compares it exactly.
        // `api_docs.html` is OLD's rendered Scalar page, kept as a verbatim snapshot.
        ignorePatterns: [
            '**/*.md',
            'public/bitfest/**',
            'resources/js/vendor/**',
            'resources/views/**',
            'src/**/*.json',
            'src/http/handlers/api_docs.html',
            'src/http/middleware/error_page.html',
            'tests/fixtures/**',
            'tools/**',
        ],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: 'resources/js/app.tsx',
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
    ]),
    // Agent worktrees live under .claude/; their copies of the suite are not this checkout's tests.
    test: { exclude: ['**/node_modules/**', '**/.claude/**', 'tools/parity/.work/**'] },
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
