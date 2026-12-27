import { describe, expect, it } from 'vitest';

import { markHandle, markMatches, markText, termMatcher } from './match';
import { feedText, type ShownBlock, type ShownSpan } from './rich-text';

/** The spans of `blocks`' first block, each as its text, in `[brackets]` when marked. */
function shown(blocks: ShownBlock[]): string {
	const block = blocks[0];
	if (block?.type !== 'paragraph' && block?.type !== 'heading') throw new Error('no spans');
	return block.spans.map((span) => (span.match ? `[${span.text}]` : span.text)).join('');
}

/** `text` with the matches of `terms` in brackets. */
function marked(text: string, terms: string[]): string {
	const matcher = termMatcher(terms);
	if (!matcher) throw new Error('no matcher');
	return shown(markMatches(feedText(text), matcher));
}

describe('termMatcher', () => {
	it('is none without a term to find', () => {
		expect(termMatcher(undefined)).toBeUndefined();
		expect(termMatcher(null)).toBeUndefined();
		expect(termMatcher([])).toBeUndefined();
		expect(termMatcher(['', '  '])).toBeUndefined();
	});

	it('is made once for a list of terms', () => {
		expect(termMatcher(['rust', 'tokio'])).toBe(termMatcher(['rust', 'tokio']));
		expect(termMatcher(['rust'])).not.toBe(termMatcher(['tokio']));
	});
});

describe('markText', () => {
	it('cuts a name at the edges of a match', () => {
		const matcher = termMatcher(['rust', '@cern'])!;
		expect(markText('rust belt city girl', matcher)).toEqual([
			{ text: 'rust', match: true },
			{ text: ' belt city girl' }
		]);
		expect(markText('The Rust Foundation 🦀', matcher)).toEqual([
			{ text: 'The ' },
			{ text: 'Rust', match: true },
			{ text: ' Foundation 🦀' }
		]);
	});

	it('finds whole words only', () => {
		const matcher = termMatcher(['rust', 'open source'])!;
		expect(markText('Rustacean, trusty', matcher)).toBeUndefined();
		expect(markText('rust_lang', matcher)).toBeUndefined();
		expect(markText('OpenSource', matcher)).toBeUndefined();
	});

	it('is none for a text without a match', () => {
		expect(markText('Ada Byte', termMatcher(['rust'])!)).toBeUndefined();
		expect(markText('', termMatcher(['rust'])!)).toBeUndefined();
	});
});

describe('markHandle', () => {
	it('finds a word anywhere in a handle', () => {
		const matcher = termMatcher(['rust'])!;
		expect(markHandle('@rust', matcher)).toEqual([{ text: '@' }, { text: 'rust', match: true }]);
		expect(markHandle('@rustlang', matcher)).toEqual([
			{ text: '@' },
			{ text: 'rust', match: true },
			{ text: 'lang' }
		]);
		expect(markHandle('@the_rust_dev', matcher)).toEqual([
			{ text: '@the_' },
			{ text: 'rust', match: true },
			{ text: '_dev' }
		]);
		expect(markHandle('@TheRustDev', matcher)).toEqual([
			{ text: '@The' },
			{ text: 'Rust', match: true },
			{ text: 'Dev' }
		]);
		// Nothing tells where a handle's words end.
		expect(markHandle('@trusty', matcher)).toEqual([
			{ text: '@t' },
			{ text: 'rust', match: true },
			{ text: 'y' }
		]);
	});

	it('finds every term in it, the longer one where two start together', () => {
		const matcher = termMatcher(['rust', 'rustlang', 'dev'])!;
		expect(markHandle('@rustlang_dev', matcher)).toEqual([
			{ text: '@' },
			{ text: 'rustlang', match: true },
			{ text: '_' },
			{ text: 'dev', match: true }
		]);
	});

	it('finds a phrase with its words run together or joined by underscores', () => {
		const matcher = termMatcher(['open source'])!;
		expect(markHandle('@OpenSource', matcher)).toEqual([
			{ text: '@' },
			{ text: 'OpenSource', match: true }
		]);
		expect(markHandle('@open_source_dev', matcher)).toEqual([
			{ text: '@' },
			{ text: 'open_source', match: true },
			{ text: '_dev' }
		]);
		expect(markHandle('@open_the_source', matcher)).toBeUndefined();
	});

	it('finds a mention as the whole handle only', () => {
		const matcher = termMatcher(['@cern'])!;
		expect(markHandle('@CERN', matcher)).toEqual([{ text: '@CERN', match: true }]);
		expect(markHandle('@cern_lab', matcher)).toBeUndefined();
		expect(markHandle('@concern', matcher)).toBeUndefined();
		// Beside the word, the mention is the longer term.
		const both = termMatcher(['rust', '@rust'])!;
		expect(markHandle('@rust', both)).toEqual([{ text: '@rust', match: true }]);
		expect(markHandle('@rustlang', both)).toEqual([
			{ text: '@' },
			{ text: 'rust', match: true },
			{ text: 'lang' }
		]);
	});

	it('finds a term of one or two letters as a whole word only', () => {
		const matcher = termMatcher(['ai', 'x', 'a b'])!;
		expect(markHandle('@AI', matcher)).toEqual([{ text: '@' }, { text: 'AI', match: true }]);
		expect(markHandle('@x', matcher)).toEqual([{ text: '@' }, { text: 'x', match: true }]);
		expect(markHandle('@brain', matcher)).toBeUndefined();
		expect(markHandle('@max', matcher)).toBeUndefined();
		expect(markHandle('@ai_news', matcher)).toBeUndefined();
		expect(markHandle('@ab', matcher)).toBeUndefined();
	});

	it('finds no hashtag and no cashtag in a handle', () => {
		const matcher = termMatcher(['#rust', '$tsla'])!;
		expect(matcher.handles).toBeUndefined();
		expect(markHandle('@rust', matcher)).toBeUndefined();
		expect(markHandle('@tsla', matcher)).toBeUndefined();
		// Nor where other terms may be in one.
		expect(markHandle('@rust', termMatcher(['#rust', 'tokio'])!)).toBeUndefined();
	});

	it('reads a term as text, not as a pattern', () => {
		const matcher = termMatcher(['a.b', 'r.st'])!;
		expect(markHandle('@rust', matcher)).toBeUndefined();
		expect(markHandle('@a.b.example', matcher)).toEqual([
			{ text: '@' },
			{ text: 'a.b', match: true },
			{ text: '.example' }
		]);
	});

	it('is none for a handle without a match', () => {
		expect(markHandle('@adabyte', termMatcher(['rust'])!)).toBeUndefined();
		expect(markHandle('', termMatcher(['rust'])!)).toBeUndefined();
	});
});

describe('markMatches', () => {
	it('finds a term in any case, as a whole word', () => {
		expect(marked('Rust is rusty, trust RUST.', ['rust'])).toBe('[Rust] is rusty, trust [RUST].');
		expect(marked('rust_lang and rust2 and rust', ['rust'])).toBe('rust_lang and rust2 and [rust]');
		expect(marked("It's Rust's turn (rust)", ['rust'])).toBe("It's [Rust]'s turn ([rust])");
	});

	it('finds every term, the longer one where two start together', () => {
		expect(marked('the state of the art of rust', ['state', 'state of the art', 'rust'])).toBe(
			'the [state of the art] of [rust]'
		);
		expect(marked('a state, of mind', ['state', 'state of the art'])).toBe('a [state], of mind');
	});

	it('finds a phrase whatever the whitespace or dash between its words', () => {
		expect(marked('state of\nthe  art', ['state of the art'])).toBe('[state of\nthe  art]');
		expect(marked('a state-of-the-art model', ['state of the art'])).toBe(
			'a [state-of-the-art] model'
		);
		expect(marked('open-source and open — source', ['open source'])).toBe(
			'[open-source] and [open — source]'
		);
		expect(marked('state. Of the art', ['state of the art'])).toBe('state. Of the art');
	});

	it('finds hashtags, mentions and cashtags as written, and a word as a hashtag', () => {
		expect(marked('#rustlang #rust @cern $TSLA', ['#rust', '@CERN', '$tsla'])).toBe(
			'#rustlang [#rust] [@cern] [$TSLA]'
		);
		expect(marked('learning #Rust and a#rust', ['rust'])).toBe('learning [#Rust] and a#[rust]');
		expect(marked('mail@cern.ch', ['@cern'])).toBe('mail@cern.ch');
	});

	it('reads a term as text, not as a pattern', () => {
		expect(marked('c++ and c+ (a|b) a.b axb [x] 1-2', ['c++', 'a.b', '(a|b)', '[x]', '1-2'])).toBe(
			'[c++] and c+ [(a|b)] [a.b] axb [[x]] [1-2]'
		);
	});

	it('finds a term anywhere in writing without spaces', () => {
		expect(marked('東京都に住んでいます', ['東京'])).toBe('[東京]都に住んでいます');
		expect(marked('café cafés', ['café'])).toBe('[café] cafés');
	});

	it('cuts spans at the edges of a match and keeps their format', () => {
		const matcher = termMatcher(['love', 'docs'])!;
		const blocks = feedText([
			{ text: 'I love ', bold: true },
			{ text: '#rust', link: 'https://x.com/hashtag/rust' },
			{ text: ' and its docs.' }
		]);
		const spans = (markMatches(blocks, matcher)[0] as { spans: ShownSpan[] }).spans;
		expect(spans).toEqual([
			{ text: 'I ', bold: true },
			{ text: 'love', bold: true, match: true },
			{ text: ' ', bold: true },
			{ text: '#rust', link: 'https://x.com/hashtag/rust' },
			{ text: ' and its ' },
			{ text: 'docs', match: true },
			{ text: '.' }
		]);
	});

	it('marks a phrase across a change of format', () => {
		const matcher = termMatcher(['love #rust'])!;
		const blocks = feedText([
			{ text: 'I love ' },
			{ text: '#rust', link: 'https://x.com/hashtag/rust' },
			{ text: '!' }
		]);
		expect((markMatches(blocks, matcher)[0] as { spans: ShownSpan[] }).spans).toEqual([
			{ text: 'I ' },
			{ text: 'love ', match: true },
			{ text: '#rust', link: 'https://x.com/hashtag/rust', match: true },
			{ text: '!' }
		]);
	});

	it('leaves code alone, and does not match across it', () => {
		const matcher = termMatcher(['rust', 'cargo build'])!;
		const blocks = feedText([
			{
				type: 'paragraph',
				spans: [{ text: 'rust ' }, { text: 'rust', code: true }, { text: ' rust' }]
			},
			{
				type: 'paragraph',
				spans: [{ text: 'cargo ' }, { text: 'x', code: true }, { text: ' build' }]
			},
			{ type: 'code', text: 'fn rust() {}' }
		]);
		const out = markMatches(blocks, matcher);
		expect(shown(out)).toBe('[rust] rust [rust]');
		expect(out[1]).toBe(blocks[1]);
		expect(out[2]).toBe(blocks[2]);
	});

	it('marks headings, list items and block quotes, nested too', () => {
		const matcher = termMatcher(['rust'])!;
		const blocks = feedText([
			{ type: 'heading', level: 2, spans: [{ text: 'Rust news' }] },
			{
				type: 'list',
				ordered: false,
				items: [
					[{ type: 'paragraph', spans: [{ text: 'no match' }] }],
					[{ type: 'blockquote', blocks: [{ type: 'paragraph', spans: [{ text: 'on rust' }] }] }]
				]
			}
		]);
		const out = markMatches(blocks, matcher);
		expect(shown(out)).toBe('[Rust] news');
		const list = out[1] as Extract<ShownBlock, { type: 'list' }>;
		const source = blocks[1] as Extract<ShownBlock, { type: 'list' }>;
		expect(list.items[0]).toBe(source.items[0]);
		const quote = list.items[1]?.[0] as Extract<ShownBlock, { type: 'blockquote' }>;
		expect(shown(quote.blocks)).toBe('on [rust]');
	});

	it('keeps text without a match as it is', () => {
		const matcher = termMatcher(['rust'])!;
		const blocks = feedText('Nothing to see here.');
		expect(markMatches(blocks, matcher)).toBe(blocks);
		expect(markMatches([], matcher)).toEqual([]);
	});

	it('leaves the picture after a word on its last piece', () => {
		const icon = { url: 'https://example.com/a.png' };
		const pieces = (text: string, term: string) => {
			const [block] = markMatches(feedText([{ text, icon }]), termMatcher([term])!);
			return block?.type === 'paragraph' ? block.spans : [];
		};
		expect(pieces('go vols', 'go')).toEqual([
			{ text: 'go', match: true },
			{ text: ' vols', icon }
		]);
		expect(pieces('go vols', 'vols')).toEqual([
			{ text: 'go ' },
			{ text: 'vols', icon, match: true }
		]);
	});
});
