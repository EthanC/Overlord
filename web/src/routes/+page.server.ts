import { createApi } from '#lib/api/client.ts';
import { loadSnapshot } from '#lib/dashboard/snapshot.ts';
import { initialViewHeight } from '#lib/dashboard/view.ts';
import { probablyPhone } from '#lib/grid/device.ts';
import { initialSidebarOpen } from '#lib/sidebar/state.ts';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ fetch, locals, request, setHeaders }) => {
	// The page holds the dashboard as it is now: never reuse it.
	setHeaders({ 'cache-control': 'no-store' });
	const headers = request.headers;
	const cookies = headers.get('cookie') ?? '';
	const initial = await loadSnapshot(createApi(fetch));
	// `<html>` is rendered with the dashboard's theme (`hooks.server.ts`).
	if ('snapshot' in initial) locals.theme = initial.snapshot.dashboard.theme;
	return {
		initial,
		/** The desktop sidebar's state, from the cookie `Sidebar.Provider` keeps. */
		sidebarOpen: initialSidebarOpen(cookies),
		/** The window's height as the browser last saved it: feeds render the rows that fill it. */
		viewHeight: initialViewHeight(cookies),
		/** Whether to render the phone layout; the browser corrects a wrong guess. */
		phone: probablyPhone(headers)
	};
};
