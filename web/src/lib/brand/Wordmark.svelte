<!--
	The wordmark alone (`brand/identity/logo/wordmark.svg`), for beside something that already
	shows the mark, and the phone's header. It takes the text colour and is never gold or
	amber. Size it by its height (`h-3.5 w-auto`): its box is 147.47 by 20, its capitals 12.
-->
<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	import { WORDMARK_PATH } from './wordmark';

	interface Props {
		class?: ClassValue;
	}

	let { class: className }: Props = $props();
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	viewBox="0 0 147.47 20"
	role="img"
	aria-label="Overlord"
	class={className}
>
	<path transform="translate(3.1 4) scale(0.01667)" fill="currentColor" d={WORDMARK_PATH} />
</svg>
