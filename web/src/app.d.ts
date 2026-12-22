// See https://svelte.dev/docs/kit/types#app.d.ts
import type { DashboardTheme } from '#lib/api/types.ts';

declare global {
	namespace App {
		// interface Error {}
		interface Locals {
			/** The theme of the dashboard the page shows (`hooks.server.ts`). */
			theme?: DashboardTheme;
		}
		// interface PageData {}
		// interface PageState {}
		// interface Platform {}
	}
}

// gridstack reads widget geometry from `gs-*` attributes.
declare module 'svelte/elements' {
	interface HTMLAttributes<T> {
		'gs-id'?: string;
		'gs-x'?: number;
		'gs-y'?: number;
		'gs-w'?: number;
		'gs-h'?: number;
		'gs-min-w'?: number;
		'gs-min-h'?: number;
		'gs-max-h'?: number;
	}
}

// oxlint-disable-next-line unicorn/require-module-specifiers -- makes this file a module
export {};
