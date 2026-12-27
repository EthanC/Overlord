// Marking, in a post, the words its feed's source found it by (`Feed.match_terms`, from
// `Source::match_terms` on the server): the spans of formatted text (`rich-text.ts`) are cut at
// the edges of each match, and the pieces inside one are marked (`ShownSpan.match`), which
// `RichSpans` shows as a `Mark`; a plain text is cut the same way (a name by `markText`, a
// handle, whose words are written together, by `markHandle`; both shown by `MarkedText`). Pure,
// so it is unit-tested.

import type { ShownBlock, ShownSpan } from './rich-text';

/** Finds a list of terms in text. Made by `termMatcher`. */
export interface TermMatcher {
	/** Global, so only for `matchAll`, which copies it and leaves its `lastIndex` alone. */
	readonly pattern: RegExp;
	/**
	 * The same for a handle with its `@` (`handlePattern`); none when no term can be in one.
	 * Global too.
	 */
	readonly handles: RegExp | undefined;
}

/** Most term lists a matcher is kept for: a dashboard's searches, with room to spare. */
const MAX_MATCHERS = 100;

const matchers = new Map<string, TermMatcher | undefined>();

/** A letter, a digit or `_`: what a word is made of. */
const WORD = String.raw`[\p{L}\p{N}_]`;

/**
 * Writing without spaces between words: a term in it is found anywhere, since nothing marks
 * where a word ends.
 */
const UNSPACED =
	/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Thai}\p{Script=Lao}\p{Script=Khmer}\p{Script=Myanmar}]/u;

/** `text` as a pattern of itself. Escapes only what a pattern reads: with `u`, no more may be. */
const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** What may stand between the words of a phrase: whitespace or a dash ("open-source"). */
const GAP = String.raw`[\s\p{Pd}]+`;

/** The pattern of one term: its words apart by a gap, whole words only. */
function termPattern(term: string): string {
	const chars = Array.from(term);
	const first = chars[0] ?? '';
	const last = chars.at(-1) ?? '';
	const body = term.split(/\s+/).map(escaped).join(GAP);
	// A word is also found as a hashtag, whose `#` is marked with it.
	const hash = /^[\p{L}\p{N}_]/u.test(first) ? '#?' : '';
	const before = UNSPACED.test(first) ? '' : `(?<!${WORD})`;
	const after = UNSPACED.test(last) ? '' : `(?!${WORD})`;
	return `${before}${hash}${body}${after}`;
}

/** A term with fewer letters than this is found in a handle as a whole word only. */
const MIN_INSIDE_HANDLE = 3;

/**
 * The pattern of one term in a handle with its `@`, or `undefined` for a term no handle holds
 * (a hashtag, a cashtag). A handle's words are written together, so a term is found anywhere in
 * it (`rust` in "@rustlang", and in "@trusty": nothing tells where a word ends there), and a
 * phrase with its words run together or joined by `_`. A mention is the whole handle, and so is
 * a term too short to mean anything inside another word (`ai` in "@brain").
 */
function handlePattern(term: string): string | undefined {
	const first = term[0] ?? '';
	if (first === '#' || first === '$') return undefined;
	const words = term.split(/\s+/);
	if (first === '@' || Array.from(words.join('')).length < MIN_INSIDE_HANDLE) {
		return termPattern(term);
	}
	return words.map(escaped).join('_*');
}

/** One pattern that finds any of `patterns`, the first of them where several start together. */
const anyOf = (patterns: string[]) => new RegExp(patterns.join('|'), 'giu');

/**
 * A matcher of `terms` (a feed's `match_terms`), or `undefined` when there is nothing to find.
 * A term is found in any case and only as whole words: `rust` in "Rust!" and "#rust", not in
 * "trust". A phrase's words may be apart by any whitespace or a dash, as X reads them. Where
 * two terms match at the same place the longer one wins. In a handle a term is found by
 * `handlePattern`'s rules instead. The matcher of a list is made once and kept, so every row
 * of a feed shares one.
 */
export function termMatcher(terms: readonly string[] | null | undefined): TermMatcher | undefined {
	if (!Array.isArray(terms)) return undefined;
	const key = terms.join('\n');
	if (matchers.has(key)) return matchers.get(key);

	const wanted = new Set<string>();
	for (const term of terms) {
		const text = typeof term === 'string' ? term.trim() : '';
		if (text) wanted.add(text);
	}
	const sorted = Array.from(wanted).toSorted((a, b) => b.length - a.length);
	const inHandles = sorted.map(handlePattern).filter((pattern) => pattern !== undefined);
	const matcher =
		sorted.length > 0
			? {
					pattern: anyOf(sorted.map(termPattern)),
					handles: inHandles.length > 0 ? anyOf(inHandles) : undefined
				}
			: undefined;

	if (matchers.size >= MAX_MATCHERS) matchers.clear();
	matchers.set(key, matcher);
	return matcher;
}

/** Where `pattern` (a matcher's) finds terms in `text`: `[start, end)` pairs, in order, apart. */
function ranges(text: string, pattern: RegExp): [number, number][] {
	const found: [number, number][] = [];
	for (const match of text.matchAll(pattern)) {
		found.push([match.index, match.index + match[0].length]);
	}
	return found;
}

/**
 * `run` (spans next to each other, none of them code) with what `pattern` (a matcher's) finds
 * in its text marked. The text is matched as one, so a phrase is found across a change of
 * format (a link in it). `undefined` when nothing matches.
 */
function markRun(run: readonly ShownSpan[], pattern: RegExp): ShownSpan[] | undefined {
	const found = ranges(run.map((span) => span.text).join(''), pattern);
	if (found.length === 0) return undefined;
	const out: ShownSpan[] = [];
	let offset = 0;
	let next = 0;
	for (const span of run) {
		const end = offset + span.text.length;
		let at = offset;
		const piece = (to: number, match: boolean) => {
			if (to <= at) return;
			const text = span.text.slice(at - offset, to - offset);
			const { icon, ...rest } = span;
			const cut: ShownSpan = { ...rest, text };
			// The picture after a span is after its last piece.
			if (icon && to === end) cut.icon = icon;
			if (match) cut.match = true;
			out.push(cut);
			at = to;
		};
		// Every match that reaches into this span; one that goes on past it stays for the next.
		for (let match = found[next]; match && match[0] < end; match = found[next]) {
			const [from, to] = match;
			piece(Math.max(from, offset), false);
			piece(Math.min(to, end), true);
			if (to > end) break;
			next += 1;
		}
		piece(end, false);
		offset = end;
	}
	return out;
}

/** A piece of a plain text; `match` when a matcher found it. */
export interface TextPiece {
	text: string;
	match?: true;
}

/**
 * `text` (a name) cut at the edges of what `matcher` finds in it, the pieces inside a match
 * marked. `undefined` when it finds nothing.
 */
export function markText(text: string, matcher: TermMatcher): TextPiece[] | undefined {
	return markRun([{ text }], matcher.pattern);
}

/**
 * `handle` (with its `@`) cut like `markText`'s text, a term found inside it too
 * (`handlePattern`). `undefined` when nothing is found.
 */
export function markHandle(handle: string, matcher: TermMatcher): TextPiece[] | undefined {
	return matcher.handles ? markRun([{ text: handle }], matcher.handles) : undefined;
}

/** `spans` with the matches marked; the same array when nothing matches. Code is left alone. */
function markSpans(spans: ShownSpan[], matcher: TermMatcher): ShownSpan[] {
	const out: ShownSpan[] = [];
	let changed = false;
	let run: ShownSpan[] = [];
	const flush = () => {
		if (run.length === 0) return;
		const marked = markRun(run, matcher.pattern);
		if (marked) changed = true;
		out.push(...(marked ?? run));
		run = [];
	};
	for (const span of spans) {
		if (span.code) {
			flush();
			out.push(span);
		} else {
			run.push(span);
		}
	}
	flush();
	return changed ? out : spans;
}

/**
 * `blocks` with every match of `matcher` in their text marked (`ShownSpan.match`): in
 * paragraphs, headings, list items and block quotes, never in code (a block or a span). A
 * block without a match is kept as it is, and so is the array when none has one.
 */
export function markMatches(blocks: ShownBlock[], matcher: TermMatcher): ShownBlock[] {
	let changed = false;
	const out = blocks.map((block): ShownBlock => {
		let marked: ShownBlock = block;
		if (block.type === 'paragraph' || block.type === 'heading') {
			const spans = markSpans(block.spans, matcher);
			if (spans !== block.spans) marked = { ...block, spans };
		} else if (block.type === 'list') {
			const items = block.items.map((item) => markMatches(item, matcher));
			if (items.some((item, index) => item !== block.items[index])) marked = { ...block, items };
		} else if (block.type === 'blockquote') {
			const inner = markMatches(block.blocks, matcher);
			if (inner !== block.blocks) marked = { ...block, blocks: inner };
		}
		if (marked !== block) changed = true;
		return marked;
	});
	return changed ? out : blocks;
}
