<!--
	The horizontal lockup (`brand/identity/logo/lockup-horizontal.svg`): the mark, a hairline
	and the wordmark, on the mark's 32 units. The wordmark and the hairline take the text
	colour, so one component serves dark and light surfaces (the files' `-light` variant).
	Size it by its height, 24 px at least (`h-6`).

	It is drawn in two pieces that meet without a gap, so that a narrow place can show the
	mark alone: `nameClass` goes on the hairline and the wordmark (the collapsed sidebar hides
	them).
-->
<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	import Mark from './Mark.svelte';
	import { WORDMARK_PATH } from './wordmark';

	interface Props {
		class?: ClassValue;
		/** For the hairline and the wordmark, the lockup's part after the mark. */
		nameClass?: ClassValue;
	}

	let { class: className, nameClass }: Props = $props();
</script>

<span role="img" aria-label="Overlord" class={['inline-flex shrink-0', className]}>
	<Mark class="h-full w-auto shrink-0" />
	<svg
		xmlns="http://www.w3.org/2000/svg"
		viewBox="32 0 120.79 32"
		aria-hidden="true"
		class={['h-full w-auto shrink-0', nameClass]}
	>
		<path d="M42 5V27" stroke="currentColor" stroke-opacity=".35" stroke-width=".5" />
		<path transform="translate(51.36 11.75) scale(0.01181)" fill="currentColor" d={WORDMARK_PATH} />
	</svg>
</span>
