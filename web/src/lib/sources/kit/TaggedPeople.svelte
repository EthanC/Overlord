<!-- The people tagged in a post's pictures and videos (read with `taggedPeople` in `tagged.ts`): a
     quiet line right below the gallery that names each of them, linked to their profile where
     they have one; resting on a name previews it (`profile-preview.svelte.ts`). In a post and in a quoted post alike. -->
<script lang="ts">
	import UserRound from '@lucide/svelte/icons/user-round';
	import UsersRound from '@lucide/svelte/icons/users-round';

	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import { contextTarget, type ShownUser } from './post-context';
	import { useProfilePreview } from './profile-preview.svelte.ts';

	interface Props {
		people: ShownUser[];
		class?: string;
	}

	let { people, class: className }: Props = $props();

	const preview = useProfilePreview();

	const Icon = $derived(people.length === 1 ? UserRound : UsersRound);
</script>

<div class={cn('flex items-start gap-1 text-xs text-muted-foreground', className)}>
	<Icon class="mt-0.5 size-3 shrink-0" aria-hidden="true" />
	<ul aria-label="Tagged in media" class="min-w-0 break-words">
		{#each people as person, index (index)}
			<li class="inline">
				{#if person.url}
					<a
						href={person.url}
						target="_blank"
						rel="noopener noreferrer"
						class="rounded-sm hover:underline"
						{@attach preview(() => person)}
					>
						<EmojiText text={contextTarget(person)} />
					</a>
				{:else}
					<span {@attach preview(() => person)}>
						<EmojiText text={contextTarget(person)} />
					</span>
				{/if}{index < people.length - 1 ? ', ' : ''}
			</li>
		{/each}
	</ul>
</div>
