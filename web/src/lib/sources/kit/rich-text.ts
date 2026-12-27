// Validation of formatted text (`RichText.svelte`): a post's body as a plain string, spans with
// marks or blocks (paragraphs, headings, lists, block quotes, code); `FeedText` in
// `server/src/sources/rich_text.rs`. Every form is read as blocks. Pure, so it is unit-tested.

import type { FeedText, JsonValue } from '#lib/api/types.ts';
import { isSafeImageUrl } from './gallery';
import { isHttp } from './link';

/** The marks a span can carry, in any mix. */
export const MARKS = ['bold', 'italic', 'underline', 'strike', 'code'] as const;
export type Mark = (typeof MARKS)[number];

/**
 * A small picture shown after a word (`FeedIcon`: the one X shows after a campaign's hashtag),
 * and the moment it stops showing, in milliseconds.
 */
export interface ShownIcon {
	url: string;
	until?: number;
}

/**
 * A span ready to show: text that is not empty, the marks that are on, a link
 * (`isSpanLink`) and the moment its text states (`time`, a date the browser can read: "6 hours ago" then tells
 * its date and time in a tooltip).
 * The other two are no part of a payload. `match`: `markMatches` (`match.ts`) sets it on the
 * pieces of a text that its feed's search found, and `RichSpans` shows them marked. `mention`:
 * the handle, without its `@`, of whom the span mentions (`mentionOf`), whose profile
 * `RichSpans` previews.
 */
export type ShownSpan = {
	text: string;
	link?: string;
	time?: string;
	/** Shown right after the text (`TextIcon.svelte`). */
	icon?: ShownIcon;
	match?: true;
	mention?: string;
} & {
	[M in Mark]?: true;
};

/** Heading levels: 1 is the largest. */
export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6;

/**
 * Lists and block quotes nest at most this deep, together (a list in a block quote is depth 2);
 * deeper ones are dropped.
 */
export const MAX_NESTING = 4;

/** Longest code block language label shown; longer ones are dropped. */
export const MAX_LANGUAGE = 32;

/** A block ready to show: never empty. */
export type ShownBlock =
	| { type: 'paragraph'; spans: ShownSpan[] }
	| { type: 'heading'; level: HeadingLevel; spans: ShownSpan[] }
	| { type: 'list'; ordered: boolean; start?: number; items: ShownBlock[][] }
	| { type: 'blockquote'; blocks: ShownBlock[] }
	| { type: 'code'; text: string; language?: string };

/** An email address's link: the address alone, with no headers (`?subject=`) after it. */
const MAILTO = /^mailto:[a-z0-9._+-]+@[a-z0-9.-]+$/i;

/** Whether a span may link to `url`: `http(s)`, or an email address (`mailto:`). */
const isSpanLink = (url: string) => isHttp(url) || MAILTO.test(url);

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

/**
 * The picture of a `FeedIcon`, or `undefined` without one that is safe to show. An end that is no
 * date is taken as passed: it was meant to have one.
 */
export function shownIcon(value: unknown): ShownIcon | undefined {
	if (!isRecord(value) || typeof value.url !== 'string') return undefined;
	const url = value.url.trim();
	if (!url || !isSafeImageUrl(url)) return undefined;
	if (value.until === undefined || value.until === null) return { url };
	const until = typeof value.until === 'string' ? Date.parse(value.until) : Number.NaN;
	return Number.isFinite(until) ? { url, until } : undefined;
}

/** Whether `span` has neither marks nor a link nor a picture, and states no time. */
export const isPlain = (span: ShownSpan) =>
	!span.link && !span.time && !span.icon && MARKS.every((mark) => !span[mark]);

/** The spans of a string or an array of `FeedSpan`s, as they are: empty and unknown ones dropped. */
function rawSpans(value: unknown): ShownSpan[] {
	if (typeof value === 'string') return value ? [{ text: value }] : [];
	if (!Array.isArray(value)) return [];
	const spans: ShownSpan[] = [];
	for (const entry of value) {
		if (!isRecord(entry) || typeof entry.text !== 'string' || !entry.text) continue;
		const span: ShownSpan = { text: entry.text };
		for (const mark of MARKS) if (entry[mark] === true) span[mark] = true;
		const link = typeof entry.link === 'string' ? entry.link.trim() : '';
		if (link && isSpanLink(link)) span.link = link;
		const time = typeof entry.time === 'string' ? entry.time.trim() : '';
		if (time && Number.isFinite(Date.parse(time))) span.time = time;
		const icon = shownIcon(entry.icon);
		if (icon) span.icon = icon;
		spans.push(span);
	}
	return spans;
}

const sameFormat = (a: ShownSpan, b: ShownSpan) =>
	a.link === b.link &&
	a.time === b.time &&
	// A picture ends its span: what follows it is another.
	!a.icon &&
	!b.icon &&
	MARKS.every((mark) => a[mark] === b[mark]);

/** `spans` with adjacent spans of the same format joined. */
function joined(spans: ShownSpan[]): ShownSpan[] {
	const out: ShownSpan[] = [];
	for (const span of spans) {
		const last = out.at(-1);
		if (last && sameFormat(last, span)) last.text += span.text;
		else out.push({ ...span });
	}
	return out;
}

/** `spans` without whitespace at the start of the first and the end of the last. */
function trimmed(spans: ShownSpan[]): ShownSpan[] {
	const out = spans.map((span) => ({ ...span }));
	for (let first = out[0]; first; first = out[0]) {
		first.text = first.text.trimStart();
		if (first.text) break;
		out.shift();
	}
	for (let last = out.at(-1); last; last = out.at(-1)) {
		last.text = last.text.trimEnd();
		if (last.text) break;
		out.pop();
	}
	return out;
}

/**
 * The handle a span mentions: its whole text is `@handle`, and it links to a page named by that
 * handle (`https://x.com/handle`, `https://example.com/@handle`), as a source links a mention.
 * A link that says `@handle` and leads elsewhere mentions nobody.
 */
function mentionOf({ text, link }: ShownSpan): string | undefined {
	if (!link || !text.startsWith('@') || text.length === 1) return undefined;
	const handle = text.slice(1);
	const page = new URL(link).pathname.split('/').findLast(Boolean) ?? '';
	return page.replace(/^@/, '').toLowerCase() === handle.toLowerCase() ? handle : undefined;
}

/** The spans to show of a string or a `FeedSpan` array: joined and trimmed, mentions told. */
function shownSpans(value: unknown): ShownSpan[] {
	const spans = trimmed(joined(rawSpans(value)));
	for (const span of spans) {
		const mention = mentionOf(span);
		if (mention) span.mention = mention;
	}
	return spans;
}

/** A heading level from anything: rounded into 1 to 6, 1 when it is no number. */
function headingLevel(value: unknown): HeadingLevel {
	if (typeof value !== 'number' || !Number.isFinite(value)) return 1;
	return Math.min(6, Math.max(1, Math.round(value))) as HeadingLevel;
}

/** Code without blank lines before and whitespace after it; indentation is kept. */
const codeText = (value: unknown) =>
	typeof value === 'string' ? value.replace(/^(?:[ \t]*\r?\n)+/, '').trimEnd() : '';

/** The blocks to show of an array of `FeedBlock`s at nesting `depth`. */
function shownBlocks(value: unknown, depth: number): ShownBlock[] {
	if (!Array.isArray(value)) return [];
	const blocks: ShownBlock[] = [];
	for (const entry of value) {
		if (!isRecord(entry)) continue;
		switch (entry.type) {
			case 'paragraph':
			case 'heading': {
				const spans = shownSpans(entry.spans);
				if (spans.length === 0) break;
				blocks.push(
					entry.type === 'heading'
						? { type: 'heading', level: headingLevel(entry.level), spans }
						: { type: 'paragraph', spans }
				);
				break;
			}
			case 'list': {
				if (depth >= MAX_NESTING || !Array.isArray(entry.items)) break;
				const items = entry.items
					.map((item) => shownBlocks(item, depth + 1))
					.filter((item) => item.length > 0);
				if (items.length === 0) break;
				const ordered = entry.ordered === true;
				const list: ShownBlock = { type: 'list', ordered, items };
				const start = entry.start;
				if (ordered && typeof start === 'number' && Number.isSafeInteger(start) && start >= 0) {
					list.start = start;
				}
				blocks.push(list);
				break;
			}
			case 'blockquote': {
				if (depth >= MAX_NESTING) break;
				const quoted = shownBlocks(entry.blocks, depth + 1);
				if (quoted.length > 0) blocks.push({ type: 'blockquote', blocks: quoted });
				break;
			}
			case 'code': {
				const text = codeText(entry.text);
				if (!text) break;
				const code: ShownBlock = { type: 'code', text };
				const language = typeof entry.language === 'string' ? entry.language.trim() : '';
				if (language && language.length <= MAX_LANGUAGE) code.language = language;
				blocks.push(code);
				break;
			}
		}
	}
	return blocks;
}

const length = (text: string) => Array.from(text).length;

/** How many characters of text `blocks` hold. */
function textLength(blocks: readonly ShownBlock[]): number {
	let sum = 0;
	for (const block of blocks) {
		if (block.type === 'code') sum += length(block.text);
		else if (block.type === 'list') for (const item of block.items) sum += textLength(item);
		else if (block.type === 'blockquote') sum += textLength(block.blocks);
		else for (const span of block.spans) sum += length(span.text);
	}
	return sum;
}

interface Budget {
	left: number;
}

/** `spans` within the budget (taken from it); cut and ended with an ellipsis when they overrun it. */
function fitSpans(spans: ShownSpan[], budget: Budget): { spans: ShownSpan[]; cut: boolean } {
	const out: ShownSpan[] = [];
	for (const span of spans) {
		const chars = Array.from(span.text);
		if (chars.length <= budget.left) {
			out.push({ ...span });
			budget.left -= chars.length;
			continue;
		}
		if (budget.left > 0) {
			// Its picture goes with the whole word.
			const { icon: _, ...rest } = span;
			out.push({ ...rest, text: chars.slice(0, budget.left).join('') });
		}
		budget.left = 0;
		const last = out.at(-1);
		if (last && isPlain(last)) last.text += '…';
		else out.push({ text: '…' });
		return { spans: out, cut: true };
	}
	return { spans: out, cut: false };
}

/** `blocks` within the budget (taken from it); cut where they overrun it, with an ellipsis. */
function fitBlocks(blocks: ShownBlock[], budget: Budget): { blocks: ShownBlock[]; cut: boolean } {
	const out: ShownBlock[] = [];
	for (const block of blocks) {
		if (block.type === 'code') {
			const chars = Array.from(block.text);
			if (chars.length <= budget.left) {
				out.push(block);
				budget.left -= chars.length;
				continue;
			}
			out.push({ ...block, text: `${chars.slice(0, budget.left).join('')}…` });
			budget.left = 0;
			return { blocks: out, cut: true };
		}
		if (block.type === 'list') {
			const items: ShownBlock[][] = [];
			for (const item of block.items) {
				const fitted = fitBlocks(item, budget);
				items.push(fitted.blocks);
				if (fitted.cut) {
					out.push({ ...block, items });
					return { blocks: out, cut: true };
				}
			}
			out.push({ ...block, items });
			continue;
		}
		if (block.type === 'blockquote') {
			const fitted = fitBlocks(block.blocks, budget);
			out.push({ ...block, blocks: fitted.blocks });
			if (fitted.cut) return { blocks: out, cut: true };
			continue;
		}
		const fitted = fitSpans(block.spans, budget);
		out.push({ ...block, spans: fitted.spans });
		if (fitted.cut) return { blocks: out, cut: true };
	}
	return { blocks: out, cut: false };
}

/**
 * The blocks of a `FeedText` to show; empty when there is no text. Accepts anything:
 *
 * - A string, or an array of spans, is one paragraph. In spans, entries without text are
 *   dropped, marks other than `true` are off, a link that is neither `http(s)` nor an
 *   email address (`mailto:`) is none and so is a time that is no date or a picture that is not
 *   safe to show.
 * - An array whose entries have a `type` is blocks. Unknown types are dropped, and so are
 *   paragraphs and headings without text, lists without items, block quotes without blocks,
 *   lists and block quotes nested deeper than `MAX_NESTING` and code without text. A heading level is rounded into 1 to 6.
 *
 * Adjacent spans of the same format are joined and each paragraph, heading and list item is
 * trimmed; code keeps its indentation but loses blank lines before it and whitespace after it.
 * The whole is cut to `max` characters of text (the last one an ellipsis).
 */
export function feedText(
	value: JsonValue | FeedText | undefined,
	max = Number.POSITIVE_INFINITY
): ShownBlock[] {
	let blocks: ShownBlock[];
	if (Array.isArray(value) && value.some((entry) => isRecord(entry) && 'type' in entry)) {
		blocks = shownBlocks(value, 0);
	} else {
		const spans = shownSpans(value);
		blocks = spans.length > 0 ? [{ type: 'paragraph', spans }] : [];
	}
	if (textLength(blocks) <= max) return blocks;
	return fitBlocks(blocks, { left: Math.max(0, max - 1) }).blocks;
}

/**
 * A `FeedText` as one line of spans, cut to `max` characters: a paragraph's or heading's spans,
 * or the plain text of several blocks; runs of whitespace as one space. `undefined` without
 * text.
 */
export function feedLine(
	value: JsonValue | FeedText | undefined,
	max: number
): ShownSpan[] | undefined {
	const blocks = feedText(value, max);
	const [first] = blocks;
	if (!first) return undefined;
	const spans =
		blocks.length === 1 && (first.type === 'paragraph' || first.type === 'heading')
			? first.spans
			: [{ text: plainText(blocks) }];
	const line = spans
		.map((span, index) => {
			let text = span.text.replace(/\s+/g, ' ');
			if (index === 0) text = text.trimStart();
			if (index === spans.length - 1) text = text.trimEnd();
			return { ...span, text };
		})
		.filter((span) => span.text);
	return line.length > 0 ? line : undefined;
}

/** The text of `spans` without its formatting. */
export function spansText(spans: readonly ShownSpan[]): string {
	return spans.map((span) => span.text).join('');
}

/** The text of `blocks` without its formatting; blocks and list items on lines of their own. */
export function plainText(blocks: readonly ShownBlock[]): string {
	return blocks
		.map((block) => {
			if (block.type === 'code') return block.text;
			if (block.type === 'list') return block.items.map(plainText).join('\n');
			if (block.type === 'blockquote') return plainText(block.blocks);
			return spansText(block.spans);
		})
		.join('\n');
}

/** The first of `keys` in `payload` that holds text (plain or formatted), as blocks; else empty. */
export function payloadText(payload: unknown, keys: readonly string[]): ShownBlock[] {
	if (!isRecord(payload)) return [];
	for (const key of keys) {
		const blocks = feedText(payload[key] as JsonValue);
		if (blocks.length > 0) return blocks;
	}
	return [];
}
