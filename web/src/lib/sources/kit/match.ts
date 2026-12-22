// Marking, in a post, the words its feed's source found it by (`Feed.match_terms`, from
// `Source::match_terms` on the server): the spans of formatted text (`rich-text.ts`) are cut at
// the edges of each match, and the pieces inside one are marked (`ShownSpan.match`), which
// `RichSpans` shows as a `Mark`; a plain text (a name, a handle) is cut the same way
// (`markText`, shown by `MarkedText`). Pure, so it is unit-tested.

import type { ShownBlock, ShownSpan } from './rich-text';

/** Finds a list of terms in text. Made by `termMatcher`. */
export interface TermMatcher {
	/** Global, so only for `matchAll`, which copies it and leaves its `lastIndex` alone. */
	readonly pattern: RegExp;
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

/**
 * A matcher of `terms` (a feed's `match_terms`), or `undefined` when there is nothing to find.
 * A term is found in any case and only as whole words: `rust` in "Rust!" and "#rust", not in
 * "trust". A phrase's words may be apart by any whitespace or a dash, as X reads them. Where
 * two terms match at the same place the longer one wins. The matcher of a list is made once and kept, so every row of a
 * feed shares one.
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
	const patterns = Array.from(wanted)
		.toSorted((a, b) => b.length - a.length)
		.map(termPattern);
	const matcher =
		patterns.length > 0 ? { pattern: new RegExp(patterns.join('|'), 'giu') } : undefined;

	if (matchers.size >= MAX_MATCHERS) matchers.clear();
	matchers.set(key, matcher);
	return matcher;
}

/** Where `matcher` finds its terms in `text`: `[start, end)` pairs, in order, apart. */
function ranges(text: string, matcher: TermMatcher): [number, number][] {
	const found: [number, number][] = [];
	for (const match of text.matchAll(matcher.pattern)) {
		found.push([match.index, match.index + match[0].length]);
	}
	return found;
}

/**
 * `run` (spans next to each other, none of them code) with the matches in its text marked.
 * The text is matched as one, so a phrase is found across a change of format (a link in it).
 * `undefined` when nothing matches.
 */
function markRun(run: readonly ShownSpan[], matcher: TermMatcher): ShownSpan[] | undefined {
	const found = ranges(run.map((span) => span.text).join(''), matcher);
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
			out.push(match ? { ...span, text, match: true } : { ...span, text });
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
 * `text` (a name, a handle with its `@`) cut at the edges of what `matcher` finds in it, the
 * pieces inside a match marked. `undefined` when it finds nothing.
 */
export function markText(text: string, matcher: TermMatcher): TextPiece[] | undefined {
	return markRun([{ text }], matcher);
}

/** `spans` with the matches marked; the same array when nothing matches. Code is left alone. */
function markSpans(spans: ShownSpan[], matcher: TermMatcher): ShownSpan[] {
	const out: ShownSpan[] = [];
	let changed = false;
	let run: ShownSpan[] = [];
	const flush = () => {
		if (run.length === 0) return;
		const marked = markRun(run, matcher);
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
