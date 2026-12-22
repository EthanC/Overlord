import { afterEach, describe, expect, it, vi } from 'vitest';

/** What a tone was asked to do, as the fake audio context recorded it. */
interface Tone {
	type: string;
	frequency: number;
	start: number;
	stop: number;
	/** The gain's envelope: the points set, in order. */
	envelope: Point[];
}

/** A point of a gain's envelope. */
interface Point {
	value: number;
	at: number;
}

/** The silence a tone starts from, its peak and the silence it ends in. */
function envelope(tone: Tone): [Point, Point, Point] {
	const [silence, peak, end] = tone.envelope;
	if (!silence || !peak || !end || tone.envelope.length !== 3) {
		throw new Error(`an envelope of ${tone.envelope.length} points`);
	}
	return [silence, peak, end];
}

/** Stands in for the browser's `AudioContext`, with the clock at 5 s. */
function fakeAudio(state: 'running' | 'suspended') {
	const tones: Tone[] = [];
	class FakeAudioContext {
		state = state;
		currentTime = 5;
		destination = {};
		createOscillator() {
			const tone: Tone = { type: '', frequency: 0, start: -1, stop: -1, envelope: [] };
			tones.push(tone);
			return {
				set type(value: string) {
					tone.type = value;
				},
				frequency: {
					set value(value: number) {
						tone.frequency = value;
					}
				},
				connect: <T>(node: T) => node,
				start: (at: number) => (tone.start = at),
				stop: (at: number) => (tone.stop = at)
			};
		}
		createGain() {
			// The gain made after an oscillator is that oscillator's.
			const tone = tones.at(-1);
			const point = (value: number, at: number) => tone?.envelope.push({ value, at });
			return {
				gain: { setValueAtTime: point, exponentialRampToValueAtTime: point },
				connect: <T>(node: T) => node
			};
		}
		resume() {
			this.state = 'running';
			return Promise.resolve();
		}
	}
	vi.stubGlobal('AudioContext', FakeAudioContext);
	return tones;
}

/** The module keeps its audio context, so each test loads it anew. */
async function load() {
	vi.resetModules();
	return import('./sound');
}

afterEach(() => vi.unstubAllGlobals());

describe('playChime', () => {
	it('sounds 1200 Hz twice, 120 ms apart, each 4 ms up and 80 ms down', async () => {
		const tones = fakeAudio('running');
		const { playChime } = await load();
		playChime();

		expect(tones.map((tone) => tone.start)).toEqual([5, expect.closeTo(5.12)]);
		let over = 0;
		for (const tone of tones) {
			expect(tone.type).toBe('sine');
			expect(tone.frequency).toBe(1200);
			const [silence, peak, end] = envelope(tone);
			expect(silence.at).toBeCloseTo(tone.start);
			expect(peak.value).toBe(0.18);
			expect(peak.at).toBeCloseTo(tone.start + 0.004);
			expect(end.value).toBeLessThan(0.001);
			expect(end.at).toBeCloseTo(tone.start + 0.084);
			expect(tone.stop).toBeGreaterThanOrEqual(end.at);
			over = end.at;
		}
		// The whole chime is over in about 200 ms.
		expect(over - 5).toBeCloseTo(0.204);
	});

	it('is silent while the browser keeps audio suspended', async () => {
		const tones = fakeAudio('suspended');
		const { playChime } = await load();
		playChime();
		await Promise.resolve();
		expect(tones).toHaveLength(0);
	});

	it('resumes audio to play when the call handles a press', async () => {
		const tones = fakeAudio('suspended');
		const { playChime } = await load();
		playChime(true);
		await Promise.resolve();
		expect(tones).toHaveLength(2);
	});
});
