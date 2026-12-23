// The terms of a `terms` config field (`FieldInput` of type `terms`): a string of words,
// phrases in double quotes and bracketed groups, edited one term at a time by `TermsInput`.

import type { TermsJoin } from '#lib/api/types.ts';

/** The word shown between two terms. */
export const JOIN_WORD: Record<TermsJoin, string> = { any: 'OR', all: 'AND' };

/**
 * Splits `text` at the spaces and commas outside double quotes and brackets. Curly quotes count
 * as straight ones, and a quote left open is closed. A bare `OR` or `AND` that only says what
 * the field already does is dropped: `OR` in an `any` field, `AND` in an `all` one. In an `all`
 * field `OR` binds the terms beside it into one bracketed group (`a OR b` is `(a OR b)`), as X
 * reads it; in an `any` field a leading `-` or `+` is dropped, as the server does. With a
 * `prefix` (`@` for account names), every term starts with it.
 */
export function splitTerms(text: string, join: TermsJoin, prefix?: string | null): string[] {
	const terms = split(text, join);
	return prefix ? terms.map((term) => (term.startsWith(prefix) ? term : prefix + term)) : terms;
}

function split(text: string, join: TermsJoin): string[] {
	const tokens: string[] = [];
	let current = '';
	let depth = 0;
	let quoted = false;
	const flush = () => {
		if (current) tokens.push(current);
		current = '';
	};
	for (const c of text) {
		if (c === '"' || c === '“' || c === '”') {
			quoted = !quoted;
			current += '"';
		} else if (c === '(' && !quoted) {
			depth += 1;
			current += c;
		} else if (c === ')' && !quoted) {
			depth = Math.max(0, depth - 1);
			current += c;
		} else if (!quoted && depth === 0 && (c === ',' || /\s/.test(c))) {
			flush();
		} else {
			current += c;
		}
	}
	if (quoted) current += '"';
	flush();

	const terms: string[] = [];
	if (join === 'any') {
		for (const token of tokens) {
			const term = token.replace(/^[-+]+/, '');
			if (term && term !== 'OR' && term !== '""') terms.push(term);
		}
		return terms;
	}
	// `all`: chains joined by OR become one group.
	let chain: string[] = [];
	let joining = false;
	const end = () => {
		if (chain.length > 1) terms.push(`(${chain.join(' OR ')})`);
		else terms.push(...chain);
		chain = [];
	};
	for (const token of tokens) {
		if (token === 'AND') continue;
		if (token === 'OR') {
			joining = chain.length > 0;
			continue;
		}
		if (!joining) end();
		chain.push(token);
		joining = false;
	}
	end();
	return terms;
}

/** The field's value for `terms`. */
export function joinTerms(terms: readonly string[]): string {
	return terms.join(' ');
}

/** Whether two terms are the same to X, which searches without regard to case. */
const sameTerm = (a: string, b: string) => a.toLocaleLowerCase() === b.toLocaleLowerCase();

/** `terms` with the terms typed in `input` added after them, leaving out repeats. */
export function addTerms(
	terms: readonly string[],
	input: string,
	join: TermsJoin,
	prefix?: string | null
): string[] {
	const out = [...terms];
	for (const term of splitTerms(input, join, prefix)) {
		if (!out.some((other) => sameTerm(other, term))) out.push(term);
	}
	return out;
}

/**
 * The terms of `terms` that the text typed in `input` repeats, by index: what `addTerms`
 * leaves out because the list has it already. A term typed twice in `input` itself is none.
 */
export function repeatedTerms(
	terms: readonly string[],
	input: string,
	join: TermsJoin,
	prefix?: string | null
): number[] {
	const typed = splitTerms(input, join, prefix);
	const found = new Set<number>();
	for (const term of typed) {
		const index = terms.findIndex((other) => sameTerm(other, term));
		if (index !== -1) found.add(index);
	}
	return [...found].toSorted((a, b) => a - b);
}

/** `terms` with the one at `from` moved to `before`, an index of `terms` from 0 to its length. */
export function moveTerm<T>(terms: readonly T[], from: number, before: number): T[] {
	const out = [...terms];
	if (from < 0 || from >= out.length) return out;
	const moved = out.splice(from, 1);
	const to = Math.max(0, Math.min(before > from ? before - 1 : before, out.length));
	out.splice(to, 0, ...moved);
	return out;
}

/** Whether dropping the term at `from` before index `before` would change nothing. */
export function staysPut(from: number, before: number): boolean {
	return before === from || before === from + 1;
}

export interface Box {
	left: number;
	right: number;
	top: number;
	bottom: number;
}

/**
 * Where a term dragged to (`x`, `y`) goes among terms laid out in `boxes` (in order, wrapping
 * onto rows): the index it goes before, from 0 to `boxes.length`. The row is the one under the
 * pointer, else the nearest; within it, before the first term whose middle is right of the
 * pointer, else after the row's last.
 */
export function dropIndex(boxes: readonly Box[], x: number, y: number): number {
	if (boxes.length === 0) return 0;
	const distance = (box: Box) => (y < box.top ? box.top - y : y > box.bottom ? y - box.bottom : 0);
	let nearest = Infinity;
	for (const box of boxes) nearest = Math.min(nearest, distance(box));
	let last = -1;
	for (const [index, box] of boxes.entries()) {
		if (distance(box) !== nearest) continue;
		if (x < (box.left + box.right) / 2) return index;
		last = index;
	}
	return last + 1;
}
