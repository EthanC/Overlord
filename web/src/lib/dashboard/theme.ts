// A dashboard's colour theme (`dashboards.theme`). The page names it in `<html data-theme>`:
// the server renders it there (`hooks.server.ts`, from `app.html`'s `%overlord.theme%`) and
// `+page.svelte` keeps it current. `app.css` holds each theme's colours.

import type { DashboardTheme } from '#lib/api/types.ts';

/** A theme as the settings offer it. */
export interface ThemeInfo {
	value: DashboardTheme;
	label: string;
	/**
	 * The browser's UI colour (`<meta name="theme-color">`): one for every colour scheme, or
	 * one per scheme (`media`) for a theme that follows the system.
	 * The theme's `--background` (`app.css`), as hex.
	 */
	browserColors: { color: string; media?: string }[];
}

/** The theme a dashboard has until it chooses one. */
export const DEFAULT_THEME: DashboardTheme = 'obsidian';

/** Every theme, in the order the settings list them. */
export const DASHBOARD_THEMES: ThemeInfo[] = [
	{
		value: 'system',
		label: 'System',
		browserColors: [
			{ color: '#090a0c', media: '(prefers-color-scheme: dark)' },
			{ color: '#f9fafb', media: '(prefers-color-scheme: light)' }
		]
	},
	{ value: 'obsidian', label: 'Obsidian', browserColors: [{ color: '#000000' }] }
];

const BY_VALUE = new Map<string, ThemeInfo>(DASHBOARD_THEMES.map((theme) => [theme.value, theme]));

/** `theme` if it is a known theme, else the default: safe to write into the page's HTML. */
export function knownTheme(theme: unknown): DashboardTheme {
	return typeof theme === 'string' && BY_VALUE.has(theme)
		? (theme as DashboardTheme)
		: DEFAULT_THEME;
}

/** The theme's details (the default's for an unknown theme). */
export function themeInfo(theme: unknown): ThemeInfo {
	return BY_VALUE.get(knownTheme(theme))!;
}
