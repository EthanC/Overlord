<!--
	One widget's page of the phone's deck. Tells the widget on it (`deck.ts`) once the page has
	been shown or been next to the one shown, which it then stays: a page already swiped past
	keeps what it rendered.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import { setDeckPage } from './deck';

	interface Props {
		/** Whether the page is the one shown or next to it. */
		near: boolean;
		children: Snippet;
	}

	let { near, children }: Props = $props();

	let latched = false;
	const reached = $derived((latched ||= near));

	setDeckPage({
		get reached() {
			return reached;
		}
	});
</script>

{@render children()}
