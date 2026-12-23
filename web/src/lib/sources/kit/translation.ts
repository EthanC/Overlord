// A text's translation (`FeedTranslation`, `server/src/sources/translation.rs`): what a source's
// upstream made of a post's text in another language, shown in the text's place by
// `PostText.svelte`, and what the post's button (`TranslateButton.svelte`) says of it. Pure, so
// it is unit-tested.

import type { FeedTranslation, JsonValue } from '#lib/api/types.ts';
import { feedText, type ShownBlock } from './rich-text';

/** A translation ready to show. */
export interface ShownTranslation {
	/** The translated text (`feedText`); never empty. */
	text: ShownBlock[];
	/** The language the text was written in, as a BCP 47 tag (`ja`, `pt-BR`), when it names one. */
	code?: string;
	/** That language's name in English ("Japanese"); absent without a `code`. */
	language?: string;
}

/** Built once: constructing an `Intl` object per call is slow. None where the browser has none. */
const LANGUAGE_NAMES = (() => {
	try {
		return new Intl.DisplayNames(['en'], { type: 'language', fallback: 'none' });
	} catch {
		return undefined;
	}
})();

/** Built once too: joins the names of several languages ("Japanese and German"). */
const LANGUAGE_LIST = (() => {
	try {
		return new Intl.ListFormat('en', { type: 'conjunction' });
	} catch {
		return undefined;
	}
})();

/** Codes that name no language: undetermined, no words, several, uncoded. */
const NO_LANGUAGE = new Set(['und', 'zxx', 'mul', 'mis']);

/** Letters and digits in parts joined by `-`, starting with a letter: what a tag can be. */
const TAG = /^[a-z]{2,8}(-[a-z0-9]{1,8})*$/i;

/**
 * The language `code` names, in English: "Japanese" for `ja`, "Brazilian Portuguese" for
 * `pt-BR`. `undefined` for anything that is no language tag, for a code that names no language
 * (`und`) and for one the browser knows no name of.
 */
export function languageName(code: unknown): string | undefined {
	if (typeof code !== 'string') return undefined;
	const tag = code.trim().replace(/_/g, '-');
	if (tag.length > 35 || !TAG.test(tag)) return undefined;
	if (NO_LANGUAGE.has(tag.split('-')[0]!.toLowerCase())) return undefined;
	try {
		return LANGUAGE_NAMES?.of(tag) || undefined;
	} catch {
		// A tag `Intl` takes for malformed.
		return undefined;
	}
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/**
 * What to show for a `FeedTranslation`, or `undefined` when there is nothing to: a value that
 * is no object, or one without text. Accepts anything. The text is read as any other
 * (`feedText`) and cut to `max` characters; a language that cannot be named is left out.
 */
export function feedTranslation(
	value: JsonValue | FeedTranslation | undefined,
	max = Number.POSITIVE_INFINITY
): ShownTranslation | undefined {
	if (!isRecord(value)) return undefined;
	const text = feedText(value.text as JsonValue, max);
	if (text.length === 0) return undefined;
	const language = languageName(value.source_language);
	if (!language) return { text };
	const code = (value.source_language as string).trim().replace(/_/g, '-');
	return { text, code, language };
}

/**
 * What says the texts of a post are `translations`: "Translated from Japanese", "Translated
 * from Japanese and German" where its texts (its own, its quoted posts') were written in
 * several languages, each named once in the order given, or "Translated" alone when none is
 * named.
 */
export function translationLabel(
	translations: readonly Pick<ShownTranslation, 'language'>[]
): string {
	const languages = [
		...new Set(translations.flatMap(({ language }) => (language ? [language] : [])))
	];
	if (languages.length === 0) return 'Translated';
	return `Translated from ${LANGUAGE_LIST?.format(languages) ?? languages.join(', ')}`;
}

/**
 * The tooltip of the button that switches a post between its `translations` and its texts as
 * written (`TranslateButton`): while the translations show (`shown`), what they were translated
 * from and what a press brings back ("Translated from Japanese · Show original"); else what a
 * press shows ("Show translation").
 */
export function translateHint(
	shown: boolean,
	translations: readonly Pick<ShownTranslation, 'language'>[]
): string {
	return shown ? `${translationLabel(translations)} · Show original` : 'Show translation';
}

/** The translation of a payload's text: its `translation` field. */
export function payloadTranslation(payload: unknown): ShownTranslation | undefined {
	return isRecord(payload) ? feedTranslation(payload.translation as JsonValue) : undefined;
}
