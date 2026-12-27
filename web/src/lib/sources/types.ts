import type { Component } from 'svelte';

import type { Feed, FeedItem } from '#lib/api/types.ts';
import type { IconComponent } from '#lib/widgets/types.ts';
import type { Together } from './kit/group';
import type { ThreadPlace } from './kit/thread';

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
	/**
	 * Where the item stands in a thread, in a feed that shows it as part of one (only for a
	 * source whose definition says `threads`): the feed then shows no rule between it and the
	 * thread's other posts, so one that follows another shows no author of its own. The same for
	 * a group (a source whose definition says `groups`), whose `start` shows the header.
	 */
	thread?: ThreadPlace;
	/** How many items the group has that this one is the `start` of. */
	count?: number;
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
	/**
	 * Whether a feed merges the source's threads: posts one author wrote one after another,
	 * each a reply to the last (`kit/thread.ts`), shown in the order they are read, as one post.
	 * Only for a source whose `item` lays a post out as its `thread` prop says, as
	 * `kit/Post.svelte` does. Not without it.
	 */
	threads?: boolean;
	/**
	 * Which items next to each other a feed shows under one header (`kit/group.ts`), such as the
	 * stars one person gave one after another. Each stays an item of its own. Only for a source
	 * whose `item` leaves the header out as its `thread` prop says; it has no `threads` then.
	 * None do without it.
	 */
	groups?: Together;
	/**
	 * The name of the server's resolver that tells the profiles of the people its items name
	 * (`ProfileResolver` in `server/src/sources/profile.rs`): resting on one then previews
	 * their profile (`kit/ProfilePreview.svelte`). No name does without it.
	 */
	profiles?: string;
	/**
	 * The name of the server's resolver that tells the posts its items reply to
	 * (`PostResolver` in `server/src/sources/parent.rs`): resting on the "Replying to" line
	 * above one then previews that post (`kit/PostPreview.svelte`). It previews none without it.
	 */
	posts?: string;
	/**
	 * What an item's link is to ("repository"), for a source whose items are not posts: the
	 * feed's context menu then says "Copy repository link", and offers no text to copy
	 * (`widgets/feed/PostMenu.svelte`). Without it an item is a post, with a link and a text.
	 */
	linkTo?: (item: FeedItem) => string;
}

/** The `rowHeight` of a source that gives none: a short item of `GenericItem`'s. */
export const DEFAULT_ROW_HEIGHT = 64;

/** Declares a source renderer; export it as the default of `sources/<id>/index.ts`. */
export function defineSource<P>(definition: SourceDefinition<P>) {
	return definition;
}
