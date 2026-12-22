<!--
	The mark: a scope with a graticule, gold metal and an amber beam on a black face, which
	stays black on every background (`brand/identity/logo/README.md`). The drawing is
	`brand/identity/logo/mark.svg`'s, inline so that a page showing several has no two
	gradients of one id. It does not turn, pulse or change with size.
-->
<script lang="ts">
	import type { ClassValue } from 'svelte/elements';

	interface Props {
		/** Names the picture; without it the mark is decoration beside a name. */
		label?: string;
		class?: ClassValue;
	}

	let { label, class: className }: Props = $props();

	const id = $props.id();
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	viewBox="0 0 32 32"
	role={label ? 'img' : undefined}
	aria-label={label}
	aria-hidden={label ? undefined : true}
	class={className}
>
	<defs>
		<linearGradient id="{id}-m" gradientUnits="userSpaceOnUse" x1="3" y1="3" x2="29" y2="29">
			<stop offset="0%" stop-color="#6B4C0E" />
			<stop offset="16%" stop-color="#D6AB32" />
			<stop offset="32%" stop-color="#F7E8AF" />
			<stop offset="44%" stop-color="#E7BF4A" />
			<stop offset="60%" stop-color="#906B17" />
			<stop offset="78%" stop-color="#D6AB32" />
			<stop offset="91%" stop-color="#F1D67B" />
			<stop offset="100%" stop-color="#B58B22" />
		</linearGradient>
	</defs>
	<circle cx="16" cy="16" r="15.5" fill="#000000" />
	<path
		d="M16 16.38L28.5 16.38L31.6 16.07L31.6 15.93L28.5 15.63L16 15.63ZM15.63 16L15.63 28.5L15.93 31.6L16.07 31.6L16.38 28.5L16.38 16ZM16 15.63L3.5 15.63L0.4 15.93L0.4 16.08L3.5 16.38L16 16.38ZM16.38 16L16.38 3.5L16.07 0.4L15.92 0.4L15.62 3.5L15.63 16Z"
		fill="url(#{id}-m)"
	/>
	<circle
		cx="16"
		cy="16"
		r="5.6"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="0.6"
		opacity="0.8"
	/>
	<path
		d="M17.15,5.87A10.2 10.2 0 0 1 26.13,14.85"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="1.6"
	/>
	<path
		d="M26.13,17.15A10.2 10.2 0 0 1 17.15,26.13"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="1.6"
	/>
	<path
		d="M14.85,26.13A10.2 10.2 0 0 1 5.87,17.15"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="1.6"
	/>
	<path
		d="M5.87,14.85A10.2 10.2 0 0 1 14.85,5.87"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="1.6"
	/>
	<path
		d="M2.98,14.52A13.1 13.1 0 0 1 14.52,2.98"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="0.75"
	/>
	<path
		d="M14.52,29.02A13.1 13.1 0 0 1 2.98,17.48"
		fill="none"
		stroke="url(#{id}-m)"
		stroke-width="0.75"
	/>
	<defs>
		<linearGradient id="{id}-b" gradientUnits="userSpaceOnUse" x1="16" y1="16" x2="10.61" y2="5.87">
			<stop offset="0" stop-color="#FFB000" stop-opacity="0.95" />
			<stop offset="0.08" stop-color="#FFB000" stop-opacity="0.684" />
			<stop offset="0.2" stop-color="#FFB000" stop-opacity="0.437" />
			<stop offset="0.4" stop-color="#FFB000" stop-opacity="0.209" />
			<stop offset="0.65" stop-color="#FFB000" stop-opacity="0.076" />
			<stop offset="1" stop-color="#FFB000" stop-opacity="0" />
		</linearGradient>
		<radialGradient id="{id}-c" gradientUnits="userSpaceOnUse" cx="16" cy="16" r="13">
			<stop offset="0" stop-color="#fff" stop-opacity=".25" />
			<stop offset=".55" stop-color="#fff" stop-opacity=".7" />
			<stop offset="1" stop-color="#fff" />
		</radialGradient>
		<mask id="{id}-d" maskUnits="userSpaceOnUse" x="0" y="0" width="32" height="32">
			<rect width="32" height="32" fill="url(#{id}-c)" />
		</mask>
	</defs>
	<g mask="url(#{id}-d)">
		<path d="M16 16L16,3A13 13 0 0 1 27.48,9.9Z" fill="url(#{id}-b)" />
	</g>
	<path d="M16 16L27.48,9.9" stroke="#FFB000" stroke-width="0.75" />
	<circle cx="16" cy="16" r="1.35" fill="#FFB000" />
</svg>
