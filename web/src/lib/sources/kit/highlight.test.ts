import { beforeAll, describe, expect, it } from 'vitest';

import {
	flatten,
	highlightCode,
	highlighterLoaded,
	loadHighlighter,
	MAX_HIGHLIGHT,
	tokenClass,
	type Token
} from './highlight';

const text = (tokens: readonly Token[]) => tokens.map((token) => token.text).join('');
const classOf = (tokens: readonly Token[], piece: string) =>
	tokens.find((token) => token.text.includes(piece))?.class;

describe('tokenClass', () => {
	it('maps scopes, their bases and nothing else', () => {
		expect(tokenClass(['hljs-keyword'])).toBe('text-syntax-keyword');
		expect(tokenClass(['hljs-title', 'function_'])).toBe('text-syntax-function');
		expect(tokenClass(['hljs-title', 'class_'])).toBe('text-syntax-type');
		expect(tokenClass(['hljs-title', 'class_', 'inherited__'])).toBe('text-syntax-type');
		expect(tokenClass(['hljs-char', 'escape_'])).toBe('text-syntax-string');
		expect(tokenClass(['hljs-comment'])).toBe('text-syntax-comment italic');
		expect(tokenClass(['hljs-punctuation'])).toBeUndefined();
		expect(tokenClass(['language-rust'])).toBeUndefined();
		expect(tokenClass([])).toBeUndefined();
		expect(tokenClass([1, null])).toBeUndefined();
	});
});

describe('flatten', () => {
	it('inherits the parent look, joins runs and drops empty text', () => {
		expect(
			flatten({
				children: [
					{ type: 'text', value: 'a' },
					{ type: 'text', value: '' },
					{
						type: 'element',
						properties: { className: ['hljs-string'] },
						children: [
							{ type: 'text', value: '"x ' },
							{
								type: 'element',
								properties: { className: ['hljs-subst'] },
								children: [{ type: 'text', value: '${y}' }]
							},
							{
								type: 'element',
								properties: { className: ['hljs-punctuation'] },
								children: [{ type: 'text', value: '"' }]
							}
						]
					},
					{ type: 'comment', value: 'ignored' },
					{ type: 'text', value: 'b' }
				]
			})
		).toEqual([
			{ text: 'a' },
			{ text: '"x ', class: 'text-syntax-string' },
			{ text: '${y}', class: 'text-foreground' },
			{ text: '"', class: 'text-syntax-string' },
			{ text: 'b' }
		]);
	});
});

describe('highlightCode', () => {
	beforeAll(async () => {
		await loadHighlighter();
	});

	it('loads lowlight once', async () => {
		expect(highlighterLoaded()).toBe(true);
		const again = loadHighlighter();
		expect(loadHighlighter()).toBe(again);
		expect(await again).toBe(true);
	});

	it('highlights a known language, keeping the text', () => {
		expect(highlighterLoaded()).toBe(true);
		const code = 'fn main() {\n    let s = "hi"; // greet\n}';
		const tokens = highlightCode(code, 'rust')!;
		expect(text(tokens)).toBe(code);
		expect(classOf(tokens, 'fn')).toBe('text-syntax-keyword');
		expect(classOf(tokens, 'main')).toBe('text-syntax-function');
		expect(classOf(tokens, '"hi"')).toBe('text-syntax-string');
		expect(classOf(tokens, '// greet')).toBe('text-syntax-comment italic');
	});

	it('takes aliases in any case and returns the cached tokens', () => {
		const code = 'const n: number = 1;';
		const tokens = highlightCode(code, ' TS ');
		expect(tokens && text(tokens)).toBe(code);
		expect(highlightCode(code, 'typescript')).toEqual(tokens);
		expect(highlightCode(code, 'ts')).toBe(tokens);
		expect(classOf(highlightCode('echo "hi"', 'sh')!, '"hi"')).toBe('text-syntax-string');
	});

	it('leaves unknown languages, no language and long code plain', () => {
		expect(highlightCode('x', 'klingon')).toBeUndefined();
		expect(highlightCode('x', '  ')).toBeUndefined();
		expect(highlightCode('a'.repeat(MAX_HIGHLIGHT + 1), 'rust')).toBeUndefined();
	});
});
