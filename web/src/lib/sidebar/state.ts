import { SIDEBAR_COOKIE_NAME } from '#lib/components/ui/sidebar/constants.ts';

/**
 * Width of the collapsed (icon) sidebar in pixels: `SIDEBAR_WIDTH_ICON` (3rem) in
 * `components/ui/sidebar/constants.ts`, at the default 16px root font size. The grid is
 * always laid out beside the collapsed sidebar; expanding it scrolls the grid instead.
 */
export const SIDEBAR_COLLAPSED_WIDTH = 48;

/**
 * Whether the desktop sidebar starts expanded, from the cookie shadcn's `Sidebar.Provider`
 * writes whenever it opens or closes (`sidebar_state=true|false`). Collapsed when the cookie
 * is missing or unreadable. `cookies` is a request's `Cookie` header: the page is rendered on
 * the server with the sidebar as it was left.
 */
export function initialSidebarOpen(cookies: string): boolean {
	for (const pair of cookies.split(';')) {
		const [name, value] = pair.trim().split('=');
		if (name === SIDEBAR_COOKIE_NAME) return value === 'true';
	}
	return false;
}
