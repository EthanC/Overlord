import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	OVERLORD_API_URL: {
		description:
			'Where pages rendered on the server read the API: the Rust server, which sets this when ' +
			'it runs the page renderer (`server/src/web/renderer.rs`). `pnpm dev` proxies `/api` ' +
			'there too (`vite.config.ts`).',
		schema: (value) => (value?.trim() || 'http://127.0.0.1:8080').replace(/\/+$/, '')
	}
});
