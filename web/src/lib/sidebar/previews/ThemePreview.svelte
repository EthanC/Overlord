<!--
	A 16:9 dashboard in the theme. System: half light, half dark. Obsidian: solid (black), its
	four widgets only outlined, cut out of it.
-->
<script lang="ts">
	import type { DashboardTheme } from '#lib/api/types.ts';

	let { theme }: { theme: DashboardTheme } = $props();

	const id = $props.id();
	const W = 48;
	const H = 27;
	const GAP = 3;
	const w = (W - 3 * GAP) / 2;
	const h = (H - 3 * GAP) / 2;
</script>

<svg viewBox="-1 -1 {W + 2} {H + 2}" class="h-full max-w-full" fill="currentColor">
	{#if theme === 'obsidian'}
		<mask id="{id}-widgets">
			<rect width={W} height={H} fill="white" />
			{#each [0, 1] as row (row)}
				{#each [0, 1] as column (column)}
					<rect
						x={GAP + column * (w + GAP)}
						y={GAP + row * (h + GAP)}
						width={w}
						height={h}
						rx="1"
						fill="none"
						stroke="black"
						stroke-width="1.25"
					/>
				{/each}
			{/each}
		</mask>
		<rect width={W} height={H} rx="1.5" mask="url(#{id}-widgets)" />
	{:else}
		<rect width={W} height={H} rx="1.5" fill-opacity="0.08" />
		<path d="M {W} 0 V {H - 1.5} A 1.5 1.5 0 0 1 {W - 1.5} {H} H 0 Z" fill-opacity="0.6" />
		<rect
			width={W}
			height={H}
			rx="1.5"
			fill="none"
			stroke="currentColor"
			vector-effect="non-scaling-stroke"
		/>
	{/if}
</svg>
