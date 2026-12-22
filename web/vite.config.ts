import adapter from '@sveltejs/adapter-node';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

/**
 * Where `pnpm dev` proxies API and WebSocket requests (the Rust server). Pages rendered on the
 * server read the API there too (`hooks.server.ts`).
 */
const apiTarget = process.env.OVERLORD_API_URL ?? 'http://127.0.0.1:8080';

export default defineConfig({
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// Pages are rendered on the server: the Rust server serves `build/client/` and passes
			// every page request on to `build/index.js`, which it runs (`server/src/web/`).
			adapter: adapter()
		})
	],
	// Tests run in jsdom: resolve `svelte` to its browser build, so runes and
	// `untrack` behave as in the app (the default server build makes them no-ops).
	resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
	ssr: {
		// gridstack's ES modules import each other without file extensions, which Node cannot
		// resolve: Vite bundles it into the server build instead.
		noExternal: ['gridstack']
	},
	server: {
		// Compile the page's modules, for the server and the browser, as soon as the dev server
		// starts, so the first page does not wait for all of them (in Docker on Windows or macOS,
		// where reading the bind mount is slow, that takes about ten seconds).
		warmup: {
			ssrFiles: ['./src/hooks.server.ts', './src/routes/+page.server.ts', './src/routes/*.svelte'],
			clientFiles: ['./src/routes/*.svelte']
		},
		// Poll for changes when file events do not arrive (Docker bind mounts).
		watch: process.env.OVERLORD_WATCH_POLL ? { usePolling: true, interval: 300 } : undefined,
		proxy: {
			// Keep the browser's Host header so the server's WebSocket origin check passes.
			'/api': { target: apiTarget, ws: true, changeOrigin: false }
		}
	},
	test: {
		include: ['src/**/*.test.ts'],
		environment: 'jsdom'
	}
});
