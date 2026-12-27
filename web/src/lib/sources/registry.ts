// Source renderers are discovered automatically: every `sources/<id>/index.ts`
// that default-exports `defineSource(...)` is registered. Sources without a
// renderer fall back to `GenericItem`.

import Rss from '@lucide/svelte/icons/rss';

import GenericItem from './GenericItem.svelte';
import { DEFAULT_ROW_HEIGHT, type SourceDefinition } from './types';

// oxlint-disable-next-line typescript/no-explicit-any
type AnySourceDefinition = SourceDefinition<any>;
/** A definition with its defaults filled in; only `linkTo` may be missing: the items are posts. */
type FilledSourceDefinition = Required<Omit<AnySourceDefinition, 'linkTo'>> &
	Pick<AnySourceDefinition, 'linkTo'>;

const modules = import.meta.glob<{ default: AnySourceDefinition }>('./*/index.ts', {
	eager: true
});

const byId = new Map(Object.values(modules).map((module) => [module.default.id, module.default]));

/**
 * A source's definition, with `GenericItem` as its item renderer when it has none,
 * `DEFAULT_ROW_HEIGHT` as its row height when it gives none, no options without any, no
 * threads and no groups unless it says so, no names for the resolvers of its profiles and
 * posts without any and no `linkTo` when its items are posts.
 */
export function getSourceDefinition(id: string): FilledSourceDefinition {
	const definition = byId.get(id);
	return {
		id,
		icon: definition?.icon ?? Rss,
		item: definition?.item ?? GenericItem,
		rowHeight: definition?.rowHeight ?? DEFAULT_ROW_HEIGHT,
		options: definition?.options ?? [],
		threads: definition?.threads ?? false,
		groups: definition?.groups ?? (() => false),
		profiles: definition?.profiles ?? '',
		posts: definition?.posts ?? '',
		linkTo: definition?.linkTo
	};
}
