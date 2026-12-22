// Syntax highlighting of code blocks (`CodeBlock.svelte`) with lowlight: highlight.js's grammars
// (its `common` set of 37 languages), producing a syntax tree instead of HTML. The tree is
// flattened into tokens that the code block renders as text, so no HTML is ever injected. The
// colours are the theme's `syntax-*` tokens (`app.css`). lowlight is loaded on demand, when the
// first code block with a language is shown.

import type { createLowlight } from 'lowlight';

type Lowlight = ReturnType<typeof createLowlight>;

/** A run of code with one look; `class` is unset for plain text. */
export interface Token {
	text: string;
	class?: string;
}

/** Code longer than this is shown plain: highlighting it could hold up the page. */
export const MAX_HIGHLIGHT = 20_000;

/** How many highlighted blocks are kept, so a row scrolled back into view is not redone. */
const CACHE_SIZE = 200;

const COMMENT = 'text-syntax-comment italic';

/**
 * Classes by highlight.js scope (`title.function` is `hljs-title function_` in the tree). A
 * scope not listed takes its base's (`title`), else its parent's look.
 */
const SCOPES: Record<string, string> = {
	keyword: 'text-syntax-keyword',
	doctag: 'text-syntax-keyword',
	'selector-pseudo': 'text-syntax-keyword',
	built_in: 'text-syntax-type',
	type: 'text-syntax-type',
	class: 'text-syntax-type',
	'title.class': 'text-syntax-type',
	'title.class.inherited': 'text-syntax-type',
	literal: 'text-syntax-number',
	number: 'text-syntax-number',
	symbol: 'text-syntax-number',
	bullet: 'text-syntax-number',
	string: 'text-syntax-string',
	regexp: 'text-syntax-string',
	char: 'text-syntax-string',
	subst: 'text-foreground',
	title: 'text-syntax-function',
	section: 'text-syntax-function font-semibold',
	'selector-id': 'text-syntax-function',
	'selector-class': 'text-syntax-function',
	attr: 'text-syntax-variable',
	attribute: 'text-syntax-variable',
	property: 'text-syntax-variable',
	variable: 'text-syntax-variable',
	'template-variable': 'text-syntax-variable',
	name: 'text-syntax-variable',
	'selector-tag': 'text-syntax-variable',
	'selector-attr': 'text-syntax-variable',
	comment: COMMENT,
	quote: COMMENT,
	meta: 'text-syntax-meta',
	addition: 'text-syntax-addition',
	deletion: 'text-syntax-deletion',
	emphasis: 'italic',
	strong: 'font-semibold',
	link: 'underline'
};

/** The class for an element of lowlight's tree by its `className`s, if its scope has a look. */
export function tokenClass(classNames: readonly unknown[]): string | undefined {
	const [first, ...rest] = classNames.filter((name): name is string => typeof name === 'string');
	if (!first?.startsWith('hljs-')) return undefined;
	const base = first.slice('hljs-'.length);
	const scope = [base, ...rest.map((name) => name.replace(/_+$/, ''))].join('.');
	return SCOPES[scope] ?? SCOPES[base];
}

interface Node {
	type?: unknown;
	value?: unknown;
	children?: unknown;
	properties?: { className?: unknown };
}

/** The tokens of a lowlight tree, in order; adjacent ones of the same look are joined. */
export function flatten(root: { children: readonly unknown[] }): Token[] {
	const tokens: Token[] = [];
	const push = (text: string, look: string | undefined) => {
		const last = tokens.at(-1);
		if (last && last.class === look) last.text += text;
		else tokens.push(look ? { text, class: look } : { text });
	};
	const walk = (nodes: readonly unknown[], look: string | undefined) => {
		for (const node of nodes as Node[]) {
			if (node.type === 'text' && typeof node.value === 'string') push(node.value, look);
			else if (node.type === 'element' && Array.isArray(node.children)) {
				const names = node.properties?.className;
				walk(node.children, (Array.isArray(names) && tokenClass(names)) || look);
			}
		}
	};
	walk(root.children, undefined);
	return tokens.filter((token) => token.text);
}

let lowlight: Lowlight | undefined;
let loading: Promise<boolean> | undefined;
const cache = new Map<string, Token[] | undefined>();

/** Whether lowlight is loaded, so `highlightCode` works right away. */
export const highlighterLoaded = () => lowlight !== undefined;

/** Loads lowlight once; resolves whether it loaded (a failed load is tried again next time). */
export function loadHighlighter(): Promise<boolean> {
	loading ??= import('lowlight').then(
		({ createLowlight, common }) => {
			lowlight = createLowlight(common);
			return true;
		},
		() => {
			loading = undefined;
			return false;
		}
	);
	return loading;
}

/**
 * `code` highlighted as `language` (a name or alias, any case: `ts`, `Rust`, `sh`), or
 * `undefined` when lowlight is not loaded yet (`loadHighlighter`), does not know the language
 * or the code is longer than `MAX_HIGHLIGHT`.
 */
export function highlightCode(code: string, language: string): Token[] | undefined {
	const name = language.trim().toLowerCase();
	if (!lowlight || !name || code.length > MAX_HIGHLIGHT) return undefined;
	const key = `${name}\u0000${code}`;
	if (cache.has(key)) return cache.get(key);
	let tokens: Token[] | undefined;
	if (lowlight.registered(name)) {
		try {
			tokens = flatten(lowlight.highlight(name, code));
		} catch {
			tokens = undefined;
		}
	}
	if (cache.size >= CACHE_SIZE) cache.delete(cache.keys().next().value as string);
	cache.set(key, tokens);
	return tokens;
}
