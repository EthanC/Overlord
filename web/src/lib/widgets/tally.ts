// The frame lit by an arrival (the "tally" of `brand/style-guide.md`; the word is the
// documents', never the interface's). When a widget announces an arrival, the overlay over its
// frame (`.widget-tally`, `app.css`) comes on in 80 ms, holds for 1.2 s and fades over the rest
// of 4 s. Its phases are CSS animations, started by the `data-lit` attribute: one that brings
// it on and one that, after the hold, takes it off. Only its `opacity` animates.
//
// An arrival while it is lit starts the hold again and never flashes: the animations are
// moved back to the moment of the rise at which the overlay was as bright as it is now. Under
// reduced motion CSS gives the overlay one stepped animation instead (lit at once, off at
// once), which starts over.

/**
 * Where on its clock an arrival puts a lit overlay that is `time` ms in: `rise` is how long it
 * takes to come on, `holdEnd` when it starts to fade and `total` when it is dark again. The
 * result is at most `rise`, so the hold follows in full.
 */
export function relitAt(time: number, rise: number, holdEnd: number, total: number): number {
	// Still coming on: let it.
	if (time <= rise) return Math.max(time, 0);
	// Holding: the hold starts again.
	if (time <= holdEnd) return rise;
	// Fading (or dark): come back on from the brightness it has.
	if (time >= total || total <= holdEnd) return 0;
	const shown = 1 - (time - holdEnd) / (total - holdEnd);
	return shown * rise;
}

/**
 * Lights `overlay`, or starts its hold again while it is lit. A tab in the background lights
 * nothing: when it returns, the feed itself says what arrived.
 */
export function lightTally(overlay: HTMLElement): void {
	if (document.visibilityState !== 'visible') return;
	const animations = overlay.getAnimations?.() ?? [];
	const [on, off] = animations;
	if (!on) {
		overlay.dataset.lit = '';
		return;
	}
	if (!off) {
		// Reduced motion: a state, shown for its whole length again.
		on.currentTime = 0;
		return;
	}
	const rise = Number(on.effect?.getComputedTiming().duration);
	const fade = off.effect?.getComputedTiming();
	const holdEnd = Number(fade?.delay);
	const total = holdEnd + Number(fade?.duration);
	// The fade's clock, which runs through its delay: the rise's stops where the rise ends.
	const time = Number(off.currentTime);
	if (![rise, holdEnd, total, time].every(Number.isFinite)) return;
	const at = relitAt(time, rise, holdEnd, total);
	for (const animation of animations) animation.currentTime = at;
}

/**
 * Call when one of `overlay`'s animations ends: once all have, the attribute goes, so nothing
 * is left running (or filling) on a frame that is dark.
 */
export function settleTally(overlay: HTMLElement): void {
	const animations = overlay.getAnimations?.() ?? [];
	if (animations.every((animation) => animation.playState === 'finished')) {
		delete overlay.dataset.lit;
	}
}
