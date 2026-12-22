import type { Handle, HandleFetch } from '@sveltejs/kit/hooks';

import { OVERLORD_API_URL } from '$app/env/private';
import { API_BASE } from '#lib/api/client.ts';
import { knownTheme } from '#lib/dashboard/theme.ts';

/**
 * The font files nearly all text is set in: the Latin subsets of Inter and of JetBrains Mono,
 * which sets the timestamps and counts of the first paint (`app.css` imports
 * `@fontsource-variable/inter` and `@fontsource-variable/jetbrains-mono`; these are their
 * files' names, before the build's hash).
 */
const TEXT_FONTS = ['inter-latin-wght-normal', 'jetbrains-mono-latin-wght-normal'];

/**
 * Names the dashboard's theme on `<html>` (`app.html`), so the first paint has its colours.
 * The page's `load` puts it in `locals.theme`; pages without one get the default.
 *
 * Also preloads the text fonts with the page's scripts and styles. The browser otherwise asks
 * for them only once it has the styles and has laid the page out, and lays all of it out again
 * (in other letters) when a font arrives. The other subsets load when text needs them.
 */
export const handle: Handle = ({ event, resolve }) =>
	resolve(event, {
		transformPageChunk: ({ html }) =>
			html.replace('%overlord.theme%', knownTheme(event.locals.theme)),
		preload: ({ type, path }) =>
			type === 'js' ||
			type === 'css' ||
			(type === 'font' && TEXT_FONTS.some((font) => path.includes(font)))
	});

/**
 * API requests a page makes while it is rendered here go straight to the Rust server: in the
 * browser `/api` is the page's own origin, but here nothing else answers it.
 *
 * They ask for uncompressed answers (`fetch` asks for gzip unless told otherwise). The server
 * is a local hop away, and having it compress a dashboard's feeds for this process to
 * decompress them doubled the time it took to load them.
 */
export const handleFetch: HandleFetch = ({ event, request, fetch }) => {
	const url = new URL(request.url);
	if (url.origin === event.url.origin && url.pathname.startsWith(`${API_BASE}/`)) {
		const forwarded = new Request(`${OVERLORD_API_URL}${url.pathname}${url.search}`, request);
		forwarded.headers.set('accept-encoding', 'identity');
		return fetch(forwarded);
	}
	return fetch(request);
};
