// The chime played for new items: one sine tone sounded twice, short and exact, made with the
// Web Audio API, so no file is loaded (`brand/style-guide.md`, "Sound"; the reference is
// `brand/identity/sound/chime-proposed.wav`). Browsers keep audio suspended until the page has been interacted with
// (autoplay policies), so `unlockAudio` resumes it on the first press or key after load.

let context: AudioContext | null = null;
let unlocking = false;

function audioContext(): AudioContext | null {
	if (context) return context;
	if (typeof AudioContext === 'undefined') return null;
	try {
		context = new AudioContext();
	} catch {
		return null;
	}
	return context;
}

/**
 * Resumes audio on the page's first pointer press or key press, once. Call it when a widget
 * starts playing sounds; a no-op on the server or once called.
 */
export function unlockAudio(): void {
	if (unlocking || typeof window === 'undefined') return;
	unlocking = true;
	const resume = () => {
		const audio = audioContext();
		if (!audio || audio.state !== 'suspended') {
			stop();
			return;
		}
		void audio.resume().then(() => {
			if (audio.state === 'running') stop();
		});
	};
	const stop = () => {
		window.removeEventListener('pointerdown', resume, true);
		window.removeEventListener('keydown', resume, true);
	};
	window.addEventListener('pointerdown', resume, true);
	window.addEventListener('keydown', resume, true);
}

/**
 * The chime: the same pitch twice, about 200 ms in all. Two pitches in a row would be the
 * start of a melody, and a tone left to ring would be soft where the look is exact. Times are
 * in seconds.
 */
export const CHIME = {
	/** The pitch of both tones, in Hz. */
	frequency: 1200,
	/** From the start of one tone to the start of the next. */
	spacing: 0.12,
	/** How long a tone takes to reach its peak. */
	attack: 0.004,
	/** How long it takes to fade out from there. */
	decay: 0.08,
	/** The gain at the peak. */
	peak: 0.18
} as const;

/** One tone of the chime, starting `at` seconds into the context's clock. */
function tone(audio: AudioContext, at: number): void {
	const oscillator = audio.createOscillator();
	const gain = audio.createGain();
	const end = at + CHIME.attack + CHIME.decay;
	oscillator.type = 'sine';
	oscillator.frequency.value = CHIME.frequency;
	// An exponential ramp cannot start from or reach 0, so silence is a gain nobody hears.
	gain.gain.setValueAtTime(0.0001, at);
	gain.gain.exponentialRampToValueAtTime(CHIME.peak, at + CHIME.attack);
	gain.gain.exponentialRampToValueAtTime(0.0001, end);
	oscillator.connect(gain).connect(audio.destination);
	oscillator.start(at);
	oscillator.stop(end + 0.02);
}

/**
 * Plays the chime. Silent while the browser keeps audio suspended, unless `gesture` (the call
 * handles a click or key press, which may resume it): a resume asked for elsewhere would wait
 * for the next press and play a stale chime then.
 */
export function playChime(gesture = false): void {
	const audio = audioContext();
	if (!audio) return;
	const play = () => {
		const now = audio.currentTime;
		tone(audio, now);
		tone(audio, now + CHIME.spacing);
	};
	if (audio.state === 'running') play();
	else if (gesture) {
		void audio.resume().then(
			() => audio.state === 'running' && play(),
			() => {}
		);
	}
}
