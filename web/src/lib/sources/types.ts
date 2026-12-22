import type { Component } from 'svelte';

import type { Feed, FeedItem } from '#lib/api/types.ts';
import type { IconComponent } from '#lib/widgets/types.ts';

/**
 * A switch a source offers every widget that shows it: how the widget shows the source's
 * items, not which items the feed holds (that is the source's config, which widgets share).
 * The widget's settings show it under "Display", and its value is kept in the widget's
 * settings under `key`.
 */
export interface SourceOption {
	/**
	 * Its key in the widget's settings: lowercase `[a-z0-9_]`, and none that a widget type
	 * keeps a setting of its own under (`notify`, `limit`).
	 */
	key: string;
	label: string;
	help?: string;
	/** Its value in a widget that has none saved. */
	default: boolean;
}

/** A source's options as one widget has them, by key (`sourceOptions`, `options.ts`). */
export type SourceOptions = Readonly<Record<string, boolean>>;

/** Props of a source's item renderer. */
export interface SourceItemProps<P = unknown> {
	item: FeedItem;
	/** `item.payload`, typed as the source's payload (generated from Rust). */
	payload: P;
	/** The feed the item is shown from: its source, its config and what the source says of it. */
	feed: Feed;
	/** The source's `options` as the widget showing the item has them. */
	options: SourceOptions;
}

/** Front-end half of a data source: its icon and how its items look. */
export interface SourceDefinition<P = unknown> {
	/** Must equal the Rust source's `SourceMeta.id`. */
	id: string;
	icon: IconComponent;
	/**
	 * Renders one item of a feed source (`output: feed`); `GenericItem` without it. A list
	 * source (`output: list`) needs none: the List widget renders its `ListItem`s.
	 */
	item?: Component<SourceItemProps<P>>;
	/**
	 * Height, in pixels, of the shortest item `item` renders (one with a single line of text).
	 * The server cannot measure rows: a feed renders there as many as fill its widget at this
	 * height (`widgets/feed/FeedWidget.svelte`). Too large a value leaves the widget's end empty
	 * until the page runs; every row too many is rendered, sent and hydrated for nothing.
	 * `DEFAULT_ROW_HEIGHT` without it.
	 */
	rowHeight?: number;
	/** Switches every widget showing the source has (see `SourceOption`); none without it. */
	options?: readonly SourceOption[];
}

/** The `rowHeight` of a source that gives none: a short item of `GenericItem`'s. */
export const DEFAULT_ROW_HEIGHT = 64;

/** Declares a source renderer; export it as the default of `sources/<id>/index.ts`. */
export function defineSource<P>(definition: SourceDefinition<P>) {
	return definition;
}
