<!-- A person or an organization someone followed, as a card (`ActivityCard.svelte`): the picture,
     the name and handle, what it says of itself, and how many repositories and followers it has
     (GitHub tells no organization's followers here). -->
<script lang="ts">
	import BookMarked from '@lucide/svelte/icons/book-marked';
	import Users from '@lucide/svelte/icons/users';

	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import Metric from '../kit/Metric.svelte';
	import { contextTarget } from '../kit/post-context';
	import type { ShownAccount } from './activity';
	import ActivityCard from './ActivityCard.svelte';

	interface Props {
		account: ShownAccount;
		class?: string;
	}

	let { account, class: className }: Props = $props();

	const user = $derived(account.user);
</script>

<ActivityCard
	url={user.url}
	avatar={user.avatar}
	owner={user.name}
	organization={account.organization}
	description={account.bio}
	class={className}
>
	{#snippet name()}
		<EmojiText text={contextTarget(user)} />
		<!-- One that has set no name is named by the handle. -->
		{#if user.handle && !user.nameless}
			<span class="text-xs font-normal text-muted-foreground">@{user.handle}</span>
		{/if}
	{/snippet}
	{#if account.repositories !== undefined || account.followers !== undefined}
		<div class="mt-0.5 flex flex-wrap items-center gap-x-4 gap-y-0.5">
			{#if account.repositories !== undefined}
				<Metric
					icon={BookMarked}
					value={account.repositories}
					label="repositories"
					singular="repository"
				/>
			{/if}
			{#if account.followers !== undefined}
				<Metric icon={Users} value={account.followers} label="followers" singular="follower" />
			{/if}
		</div>
	{/if}
</ActivityCard>
