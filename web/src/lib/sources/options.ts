// A source's options (`SourceDefinition.options`): switches every widget showing the source
// has, kept in the widget's settings. Pure, so it is unit-tested.

import type { SourceOption, SourceOptions } from './types';

/**
 * `options` as a widget with `settings` has them: each one's saved value, or its default when
 * the settings hold none (or something that is no boolean).
 */
export function sourceOptions(
	options: readonly SourceOption[],
	settings: Readonly<Record<string, unknown>>
): SourceOptions {
	const values: Record<string, boolean> = {};
	for (const option of options) {
		const saved = settings[option.key];
		values[option.key] = typeof saved === 'boolean' ? saved : option.default;
	}
	return values;
}
