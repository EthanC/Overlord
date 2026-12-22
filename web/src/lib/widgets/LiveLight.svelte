<!--
	The live light of a widget's frame, after its title: a 6 px disc, green while the feed works,
	amber while it is stalled (a rate limit, a lost connection) and red while it fails; a ring
	while it is idle, starting or not yet heard from. It is steady: it never pulses. A change of
	state fades over `--motion-slow`, except the first state, which shows at once
	(`brand/style-guide.md`, "The frame devices").

	Its tooltip says why, and counts down to what is due: the next refresh, the end of the limit,
	the next attempt (`light.ts`). The colour is never the only sign: the name carries the state,
	and a stalled or failing feed states its message in the widget's body (`LiveBody`).
-->
<script lang="ts">
	import type { FeedState, FeedStatus } from '#lib/api/types.ts';
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { secondClock } from '#lib/time.svelte.ts';

	import { lightDetail } from './light';

	interface Props {
		/** The feed's status; `null` until the server has said. */
		status: FeedStatus | null;
	}

	let { status }: Props = $props();

	const NAMES: Record<FeedState, string> = {
		ok: 'Live',
		warning: 'Stalled',
		error: 'Failing',
		starting: 'Starting',
		idle: 'Idle'
	};
	const COLORS: Record<FeedState, string> = {
		ok: 'border-success bg-success',
		warning: 'border-signal bg-signal',
		error: 'border-destructive bg-destructive',
		starting: 'border-ring',
		idle: 'border-ring'
	};

	/** Whether a change fades: only once the first state has been painted. */
	let fades = $state(false);
	const known = $derived(status !== null);
	$effect(() => {
		if (!known) return;
		// The first frame's callbacks run before it is painted, the second's after.
		let frame = requestAnimationFrame(() => {
			frame = requestAnimationFrame(() => (fades = true));
		});
		return () => cancelAnimationFrame(frame);
	});
</script>

<!-- `content` is read only while the tooltip shows, so nothing ticks until then. -->
<SimpleTooltip
	content={lightDetail(status, secondClock.now)}
	contentClass="wrap-anywhere tabular-nums"
	side="bottom"
	tabindex={-1}
>
	{#snippet child({ props: { type: _button, ...props } })}
		<!-- A 24 px target around the disc; the margins keep the disc where it would be alone. -->
		<span
			{...props}
			role="img"
			aria-label={status ? NAMES[status.state] : 'Status unknown'}
			class="-mx-[9px] flex size-6 shrink-0 items-center justify-center"
		>
			<span
				class={[
					'size-1.5 rounded-full border',
					status ? COLORS[status.state] : 'border-ring',
					fades && 'transition-colors duration-(--motion-slow) ease-linear'
				]}
			></span>
		</span>
	{/snippet}
</SimpleTooltip>
