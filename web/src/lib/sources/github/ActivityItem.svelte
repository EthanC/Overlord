<!--
	Something someone did on GitHub, laid out as a post is (`kit/Post.svelte`): their avatar,
	name and handle and its age, what they did in the place of a post's text, then the repository
	or the account as a card (`RepositoryCard.svelte`, `AccountCard.svelte`), or the repository's name over the title of the issue,
	pull request or release. A fork's card is of the fork, under a line that names and links to the
	original, drawn as a "Replying to" line is (`kit/PostContext.svelte`). GitHub has no page for
	what they did, so the row is no link and neither is its age: only the people and things in it
	are.

	One person's stars, or follows, next to each other share a header (`doneTogether`,
	`activity.ts`): the first says how many there are, and each of the others is its card alone, in the same column.
-->
<script lang="ts">
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import CircleDot from '@lucide/svelte/icons/circle-dot';
	import FolderPlus from '@lucide/svelte/icons/folder-plus';
	import GitFork from '@lucide/svelte/icons/git-fork';
	import GitMerge from '@lucide/svelte/icons/git-merge';
	import GitPullRequest from '@lucide/svelte/icons/git-pull-request';
	import GitPullRequestClosed from '@lucide/svelte/icons/git-pull-request-closed';
	import Star from '@lucide/svelte/icons/star';
	import Tag from '@lucide/svelte/icons/tag';
	import UserPlus from '@lucide/svelte/icons/user-plus';

	import type { GitHubActivity } from '#lib/api/bindings/GitHubActivity.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { contextTarget } from '../kit/post-context';
	import PostContext from '../kit/PostContext.svelte';
	import ProfileLink from '../kit/ProfileLink.svelte';
	import { continuesThread, threadGoesOn } from '../kit/thread';
	import Timestamp from '../kit/Timestamp.svelte';
	import UserBadges from '../kit/UserBadges.svelte';
	import ViewableAvatar from '../kit/ViewableAvatar.svelte';
	import type { SourceItemProps } from '../types';
	import AccountCard from './AccountCard.svelte';
	import { doneTimes, shownActivity } from './activity';
	import RepositoryCard from './RepositoryCard.svelte';

	let { item, payload, thread, count }: SourceItemProps<GitHubActivity> = $props();

	/** GitHub's own icons, as near as Lucide has them. What is reopened is open. */
	const ICONS = {
		starred: Star,
		created: FolderPlus,
		forked: GitFork,
		followed: UserPlus,
		released: Tag,
		issue_opened: CircleDot,
		issue_closed: CircleCheck,
		issue_reopened: CircleDot,
		pull_request_opened: GitPullRequest,
		pull_request_closed: GitPullRequestClosed,
		pull_request_merged: GitMerge,
		pull_request_reopened: GitPullRequest
	};

	const shown = $derived(shownActivity(payload));
	const author = $derived(shown.author);
	const repository = $derived(shown.repository);
	/** Whether the item stands under the header of the one above it. */
	const follows = $derived(continuesThread(thread));
	const done = $derived(count ? doneTimes(shown, count) : shown.done);
	const Icon = $derived(shown.action && ICONS[shown.action]);
</script>

<div
	class={[
		'flex flex-col gap-2 px-4',
		follows ? 'pt-1' : 'pt-3',
		threadGoesOn(thread) ? 'pb-1' : 'pb-3'
	]}
>
	{#if shown.forkedFrom}
		<PostContext context={shown.forkedFrom} />
	{/if}
	<div class="flex gap-3">
		{#if follows}
			<!-- The avatar's column, kept empty: the group's first item shows whose it is. -->
			<span class="w-9 shrink-0" aria-hidden="true"></span>
		{:else}
			<ViewableAvatar
				name={author.name}
				src={author.avatar}
				hue={author.hue}
				size={36}
				class="self-start"
			/>
		{/if}
		<div class="flex min-w-0 flex-1 flex-col gap-1">
			{#if follows}
				<!-- Each item is a row of the feed: a screen reader hears whose this one is, too. -->
				<span class="sr-only">{contextTarget(author)}: {shown.done}</span>
			{:else}
				<div class="flex items-baseline gap-1.5">
					<span class="flex min-w-0 items-baseline gap-1.5">
						<ProfileLink
							href={author.url}
							person={author}
							class="min-w-8 truncate font-semibold hover:underline"
						>
							<EmojiText text={contextTarget(author)} />
						</ProfileLink>
						{#if author.badges}
							<UserBadges badges={author.badges} class="-ml-0.5 self-center" />
						{/if}
						<!-- Someone who has set no name is named by their handle. -->
						{#if author.handle && !author.nameless}
							<ProfileLink
								href={author.url}
								person={author}
								tabindex={author.url ? -1 : undefined}
								class="-mb-1 truncate pb-1 text-xs text-muted-foreground hover:underline"
							>
								@{author.handle}
							</ProfileLink>
						{/if}
					</span>
					<span class="text-xs text-dim-foreground" aria-hidden="true">·</span>
					<Timestamp iso={item.published_at} />
				</div>
				<!-- Where a post has its text. -->
				<p class="flex items-center gap-1.5 text-muted-foreground">
					{#if Icon}
						<Icon class="size-3.5 shrink-0" aria-hidden="true" />
					{/if}
					{done}
				</p>
			{/if}
			{#if shown.subject}
				<!-- `break-words`: a title may be one long word. -->
				<div class="mt-0.5 flex flex-col gap-0.5">
					{#if repository}
						<!-- The name gives way, not the number. -->
						<span class="flex min-w-0 items-baseline gap-1.5 text-xs text-muted-foreground">
							{#if repository.url}
								<a
									href={repository.url}
									target="_blank"
									rel="noopener noreferrer"
									class="truncate rounded-sm hover:underline"
								>
									{repository.name}
								</a>
							{:else}
								<span class="truncate">{repository.name}</span>
							{/if}
							{#if shown.subject.number !== undefined}
								{#if shown.url}
									<!-- The title is the keyboard's way there. -->
									<a
										href={shown.url}
										target="_blank"
										rel="noopener noreferrer"
										tabindex={-1}
										class="shrink-0 text-dim-foreground type-figure hover:underline"
									>
										#{shown.subject.number}
									</a>
								{:else}
									<span class="shrink-0 text-dim-foreground type-figure">
										#{shown.subject.number}
									</span>
								{/if}
							{/if}
						</span>
					{/if}
					{#if shown.url}
						<a
							href={shown.url}
							target="_blank"
							rel="noopener noreferrer"
							class="line-clamp-3 rounded-sm font-medium break-words hover:underline"
						>
							<EmojiText text={shown.subject.title} />
						</a>
					{:else}
						<span class="line-clamp-3 font-medium break-words">
							<EmojiText text={shown.subject.title} />
						</span>
					{/if}
				</div>
			{:else if repository}
				<RepositoryCard {repository} class={follows ? undefined : 'mt-1.5'} />
			{:else if shown.followed}
				<AccountCard account={shown.followed} class={follows ? undefined : 'mt-1.5'} />
			{/if}
		</div>
	</div>
</div>
