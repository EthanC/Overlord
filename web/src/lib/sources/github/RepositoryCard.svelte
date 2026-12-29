<!-- A repository someone starred, created or forked, as a card (`ActivityCard.svelte`): its
     owner's picture, its name, its description, the language it is written in and its stars. The
     language has a dot in the colour GitHub gives it, which says nothing its name does not. One
     that GitHub tells nothing of is its name alone. -->
<script lang="ts">
	import Star from '@lucide/svelte/icons/star';

	import Metric from '../kit/Metric.svelte';
	import type { ShownRepository } from './activity';
	import ActivityCard from './ActivityCard.svelte';

	interface Props {
		repository: ShownRepository;
		class?: string;
	}

	let { repository, class: className }: Props = $props();

	/** Its owner, with the slash, and its name: where they do not fit on a line, it breaks there. */
	const cut = $derived(repository.name.indexOf('/') + 1);
	const owner = $derived(repository.name.slice(0, Math.max(0, cut - 1)) || repository.name);
</script>

<ActivityCard
	url={repository.url}
	avatar={repository.avatar}
	{owner}
	organization={repository.organization}
	description={repository.description}
	class={className}
>
	{#snippet name()}
		{repository.name.slice(0, cut)}<wbr />{repository.name.slice(cut)}
	{/snippet}
	{#if repository.language || repository.stars !== undefined}
		<div class="mt-0.5 flex flex-wrap items-center gap-x-4 gap-y-0.5">
			{#if repository.language}
				<span class="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
					{#if repository.language.color}
						<!-- The hairline keeps a dot the colour of the card apart from it. -->
						<span
							class="size-2.5 shrink-0 rounded-full border border-border"
							style:background-color={repository.language.color}
							aria-hidden="true"
						></span>
					{/if}
					<span class="truncate">{repository.language.name}</span>
				</span>
			{/if}
			{#if repository.stars !== undefined}
				<Metric icon={Star} value={repository.stars} label="stars" singular="star" />
			{/if}
		</div>
	{/if}
</ActivityCard>
