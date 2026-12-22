import type { Component } from 'svelte';

import type { SourceMeta, SourceOutput, Widget } from '#lib/api/types.ts';

/** Any icon component (e.g. from `@lucide/svelte`). */
// oxlint-disable-next-line typescript/no-explicit-any
export type IconComponent = Component<any>;

export type WidgetSettings = Record<string, unknown>;

/** Props every widget component receives. */
export interface WidgetProps<S extends WidgetSettings = WidgetSettings> {
	widget: Widget;
	/** `defaultSettings` merged with the widget's stored settings. */
	settings: S;
	/** Metadata of the widget's source, when it has a feed. */
	source: SourceMeta | undefined;
}

/** Props of a widget type's settings editor. */
export interface WidgetSettingsProps<S extends WidgetSettings = WidgetSettings> {
	/**
	 * Editable copy, bound by the settings panel: declare it `$bindable()` and mutate it in
	 * place (it is reactive state).
	 */
	settings: S;
}

/** Props of a widget type's header action (`WidgetDefinition.headerAction`). */
export interface WidgetHeaderActionProps<S extends WidgetSettings = WidgetSettings> {
	widget: Widget;
	/** `defaultSettings` merged with the widget's stored settings. */
	settings: S;
	/** The widget's title, for accessible names. */
	title: string;
	/** Saves new settings for the widget (all of them); failures are shown as a toast. */
	onsettings: (settings: S) => Promise<void>;
}

export interface WidgetDefinition<S extends WidgetSettings = WidgetSettings> {
	/** Stable id stored as `widgets.kind`. Lowercase `[a-z0-9_-]`. */
	kind: string;
	name: string;
	description: string;
	/** Default icon of widgets of this type (feed widgets use their source's icon). */
	icon: IconComponent;
	/**
	 * Size in grid cells when added (`grid/screen.ts`). A cell is about 40 px wide on every
	 * screen (a twelfth of a slot, `CELLS_PER_SLOT`) and a 24th of the window high. A width
	 * of 12 (or a multiple, or a number that divides 12) fills a screen exactly with widgets
	 * side by side, since every screen shows a whole number of slots. A test checks it
	 * (`grid/screen.test.ts`).
	 */
	defaultSize: { w: number; h: number };
	/**
	 * Smallest size in grid cells. Its width must divide 12 (`CELLS_PER_SLOT`): a screen
	 * shows a whole number of slots, so only such a width fills every screen exactly with
	 * widgets at their smallest side by side. Another leaves room over on some screens that
	 * the next widget does not fit (8 fills a 1080p screen's 48 columns, not a 1440p one's
	 * 60). A test checks it (`grid/screen.test.ts`).
	 */
	minSize: { w: number; h: number };
	/** Whether the widget is backed by a data source feed. */
	usesFeed: boolean;
	/**
	 * Id of the source a new widget of this type starts with, when it uses a feed. If the
	 * server lacks it, or it needs configuration that has no default, the first source that
	 * needs none is used. The widget's settings switch it to another source.
	 */
	defaultSource?: string;
	/**
	 * What the sources of a widget with a feed produce (`SourceMeta.output`): `feed` (the
	 * default), items that pile up as they arrive, or `list`, a list each push replaces. Only
	 * such sources are offered when the widget is added and in its settings.
	 */
	sourceOutput?: SourceOutput;
	defaultSettings: S;
	component: Component<WidgetProps<S>>;
	/** Optional editor shown in the widget's settings panel (`WidgetSettings.svelte`). */
	settingsComponent?: Component<WidgetSettingsProps<S>>;
	/**
	 * Optional control in the widget's header, before the settings button (e.g. the feed's
	 * notification button). It shows on a locked dashboard too, and is hidden while the
	 * settings panel is open (whose Save would undo its change) or a removal is confirmed.
	 * Render one `size-7` ghost icon button, like the header's own.
	 */
	headerAction?: Component<WidgetHeaderActionProps<S>>;
}

/** Declares a widget type; export it as the default of `widgets/<kind>/index.ts`. */
export function defineWidget<S extends WidgetSettings>(definition: WidgetDefinition<S>) {
	return definition;
}
