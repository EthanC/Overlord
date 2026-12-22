// Widget types are discovered automatically: every `widgets/<kind>/index.ts`
// that default-exports `defineWidget(...)` is registered.

import type { SourceMeta, Widget } from '#lib/api/types.ts';
import { initialSource } from '#lib/sources/config.ts';
import type { WidgetDefinition, WidgetSettings } from './types';

// oxlint-disable-next-line typescript/no-explicit-any
type AnyWidgetDefinition = WidgetDefinition<any>;

const modules = import.meta.glob<{ default: AnyWidgetDefinition }>('./*/index.ts', {
	eager: true
});

export const widgetDefinitions: readonly AnyWidgetDefinition[] = Object.values(modules)
	.map((module) => module.default)
	.toSorted((a, b) => a.name.localeCompare(b.name));

const byKind = new Map(widgetDefinitions.map((definition) => [definition.kind, definition]));

export function getWidgetDefinition(kind: string): AnyWidgetDefinition | undefined {
	return byKind.get(kind);
}

/** Whether widgets of this type can use `source`: they have a feed, of its output. */
export function acceptsSource(
	definition: AnyWidgetDefinition | undefined,
	source: SourceMeta
): boolean {
	return !!definition?.usesFeed && source.output === (definition.sourceOutput ?? 'feed');
}

/**
 * The source a widget of this type starts on (when added, or when it has none it can use):
 * its `defaultSource`, else the first source it accepts that needs no configuration.
 * `undefined` for a type without a feed, or when no source can be used that way.
 */
export function startingSource(
	definition: AnyWidgetDefinition | undefined,
	sources: readonly SourceMeta[]
): SourceMeta | undefined {
	const accepted = sources.filter((source) => acceptsSource(definition, source));
	return initialSource(accepted, definition?.defaultSource);
}

/** Smallest size of a widget of an unknown type, in grid cells. */
const FALLBACK_MIN_SIZE = { w: 4, h: 2 };

/** The smallest size, in grid cells, of widgets of type `kind`. */
export function widgetMinSize(kind: string): { w: number; h: number } {
	return getWidgetDefinition(kind)?.minSize ?? FALLBACK_MIN_SIZE;
}

/** A widget's settings with the type's defaults filled in. */
export function resolveSettings(
	definition: AnyWidgetDefinition | undefined,
	widget: Widget
): WidgetSettings {
	const stored =
		widget.settings && typeof widget.settings === 'object' && !Array.isArray(widget.settings)
			? (widget.settings as WidgetSettings)
			: {};
	return { ...definition?.defaultSettings, ...stored };
}
