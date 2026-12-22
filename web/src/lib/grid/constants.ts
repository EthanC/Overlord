import type { WidgetMargin, WidgetRadius } from '#lib/api/types.ts';

/** How many cells a grid has. Widget layouts are in these cells. */
export interface GridDimensions {
	columns: number;
	/** The desktop grid always fills the window's height, so row height scales with the window. */
	rows: number;
}

/**
 * Gap around each widget in pixels, per dashboard `widget_margin` level. Two
 * neighbouring widgets are twice this far apart, so the gaps follow Tailwind's
 * spacing scale, which shadcn-svelte uses for gaps (`gap-2`, `gap-4`, `gap-6`: 8, 16
 * and 24 px). The resize handles live in this gap, or straddle the widget's edge when
 * it is narrower (`app.css`).
 */
export const WIDGET_MARGIN_PX: Record<WidgetMargin, number> = {
	none: 0,
	small: 4,
	medium: 8,
	large: 12
};

/** The `widget_margin` levels in the order the settings list them. */
export const WIDGET_MARGIN_OPTIONS: { value: WidgetMargin; label: string }[] = [
	{ value: 'none', label: 'None' },
	{ value: 'small', label: 'Small' },
	{ value: 'medium', label: 'Medium' },
	{ value: 'large', label: 'Large' }
];

/**
 * Corner radius of each widget, per dashboard `widget_radius` level, as a CSS length
 * on shadcn-svelte's radius scale (`--radius-md`, `--radius-xl` and `--radius-2xl` in
 * `app.css`; spelled out from `--radius` because `@theme inline` does not emit those
 * variables). Applied through `--widget-radius` on the grid and the mobile deck.
 */
export const WIDGET_RADIUS: Record<WidgetRadius, string> = {
	none: '0px',
	small: 'calc(var(--radius) - 2px)',
	medium: 'calc(var(--radius) + 4px)',
	large: 'calc(var(--radius) + 8px)'
};

/** The `widget_radius` levels in the order the settings list them. */
export const WIDGET_RADIUS_OPTIONS: { value: WidgetRadius; label: string }[] = [
	{ value: 'none', label: 'None' },
	{ value: 'small', label: 'Small' },
	{ value: 'medium', label: 'Medium' },
	{ value: 'large', label: 'Large' }
];
/** Below this width the dashboard switches to the swipeable mobile deck. */
export const DESKTOP_MEDIA_QUERY = '(min-width: 768px)';
