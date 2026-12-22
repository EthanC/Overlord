import { describe, expect, it } from 'vitest';

import { feedNote, MAX_NOTE_TEXT, MAX_NOTE_TITLE, payloadNote } from './note';

describe('feedNote', () => {
	it('reads a full note', () => {
		expect(
			feedNote({ text: 'Flashing lights.', title: 'Content warning', tone: 'warning' })
		).toEqual({ text: 'Flashing lights.', title: 'Content warning', tone: 'warning' });
	});

	it('defaults the tone to info and leaves out a missing or empty title', () => {
		expect(feedNote({ text: 'Context.' })).toEqual({ text: 'Context.', tone: 'info' });
		expect(feedNote({ text: 'Context.', title: '  ', tone: 'loud' })).toEqual({
			text: 'Context.',
			tone: 'info'
		});
	});

	it('trims and keeps line breaks inside the text', () => {
		expect(feedNote({ text: '  one\ntwo  ' })?.text).toBe('one\ntwo');
	});

	it('is no note without text', () => {
		for (const value of [
			undefined,
			null,
			'text',
			42,
			[],
			{},
			{ text: '' },
			{ text: ' ' },
			{ text: 3 }
		])
			expect(feedNote(value as never)).toBeUndefined();
	});

	it('cuts long text and titles short', () => {
		const note = feedNote({ text: 'a'.repeat(MAX_NOTE_TEXT + 5), title: 'b'.repeat(500) });
		expect(Array.from(note!.text)).toHaveLength(MAX_NOTE_TEXT);
		expect(note!.text.endsWith('…')).toBe(true);
		expect(Array.from(note!.title!)).toHaveLength(MAX_NOTE_TITLE);
	});

	it('does not split a character made of two code units', () => {
		const note = feedNote({ text: '😀'.repeat(MAX_NOTE_TEXT + 1) });
		expect(note!.text).toBe(`${'😀'.repeat(MAX_NOTE_TEXT - 1)}…`);
	});
});

describe('payloadNote', () => {
	it('reads the note field of an object payload', () => {
		expect(payloadNote({ body: 'Hi', note: { text: 'Edited.' } })).toEqual({
			text: 'Edited.',
			tone: 'info'
		});
		expect(payloadNote({ body: 'Hi' })).toBeUndefined();
		expect(payloadNote(['note'])).toBeUndefined();
		expect(payloadNote(undefined)).toBeUndefined();
	});
});
