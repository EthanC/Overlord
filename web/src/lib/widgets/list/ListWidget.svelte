<!--
	The list a list source keeps up to date (a shadcn `Item.Group`), in the source's order, up
	to the widget's limit: each item a row with an optional avatar or picture (a button that
	opens it in the media viewer), title (a link, with the item's `url`), description (formatted
	text, its links included) and actions (links shown as buttons). Each list the source pushes replaces
	the last (`ListStore`); with the dashboard's "Animate New Items" on, a row that stays in the
	list slides from its old place to its new one, at the dashboard's speed. Rows off screen
	skip rendering (`content-visibility`).
-->
<script lang="ts">
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
	import { flip } from 'svelte/animate';
	import { cubicOut } from 'svelte/easing';
	import { prefersReducedMotion } from 'svelte/motion';

	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Item from '#lib/components/ui/item/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { arrivalDuration } from '#lib/dashboard/arrival.ts';
	import { getDashboard } from '#lib/dashboard/store.svelte.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { listStore } from '#lib/feeds/list.svelte.ts';
	import Avatar from '#lib/sources/kit/Avatar.svelte';
	import RichSpans from '#lib/sources/kit/RichSpans.svelte';
	import TextIcon from '#lib/sources/kit/TextIcon.svelte';
	import { mediaViewer } from '#lib/sources/kit/viewer.svelte.ts';
	import LiveBody from '../LiveBody.svelte';
	import { keepLive } from '../status.svelte';
	import type { WidgetProps } from '../types';
	import { listSettings, MEDIA_PX, rowPicture, shownRows } from './list';
	import ListImage from './ListImage.svelte';

	let { widget, settings, source }: WidgetProps = $props();

	const dashboard = getDashboard();
	/** How long a row takes to move to its new place when the list is reordered (0: at once). */
	const moveMs = $derived(
		dashboard.animateArrivals && !prefersReducedMotion.current
			? arrivalDuration(dashboard.arrivalMs)
			: 0
	);

	const feed = $derived(widget.feed);
	/** Whether the widget's source pushes lists (a feed source's items cannot show here). */
	const listsItems = $derived(source?.output === 'list');
	// A store made while the page hydrates starts with the list the server rendered.
	const store = $derived(
		feed && listsItems ? listStore(feed.id, dashboard.listSeed(feed.id)) : null
	);

	// Keep the store live while this widget shows it; the frame's light shows the feed's state.
	keepLive(() => store);

	const style = $derived(listSettings(settings));
	const rows = $derived(store ? shownRows(store.items, style.limit) : []);
	/** What the widget says of a source whose items cannot show here. */
	const notAList = $derived(
		feed && !listsItems
			? `${source?.name ?? feed.source} doesn't provide a list. Open the settings to choose a source that does.`
			: undefined
	);
</script>

<LiveBody
	{store}
	empty={rows.length === 0}
	emptyText="This list is empty. Items appear here as soon as the source sends them."
	missing={notAList}
>
	{#snippet children()}
		<ScrollArea class="min-h-0 flex-1" viewportClass="overscroll-contain">
			<Item.Group class="@container p-3" aria-label={widget.title || source?.name || 'List'}>
				{#each rows as row (row.id)}
					{const picture = $derived(rowPicture(row))}
					<div
						role="listitem"
						class="[contain-intrinsic-size:auto_3.5rem] [content-visibility:auto]"
						animate:flip={{ duration: moveMs, easing: cubicOut }}
					>
						<Item.Root size="xs">
							{#if row.media?.type === 'avatar'}
								<Item.Media>
									{#key row.media.src}
										<Avatar
											name={row.media.name}
											src={row.media.src}
											hue={row.media.hue}
											size={MEDIA_PX}
										/>
									{/key}
								</Item.Media>
							{:else if row.media?.type === 'image' && picture}
								<!-- The picture clips itself, so its button's focus outline shows. -->
								<Item.Media variant="image" class="overflow-visible">
									<ListImage
										src={row.media.src}
										alt={row.media.alt}
										name={picture.alt}
										size={MEDIA_PX}
										onopen={() => mediaViewer.show([picture], 0, { postUrl: row.url })}
									/>
								</Item.Media>
							{/if}
							{#if row.title || row.description}
								<Item.Content class="min-w-0">
									{#if row.title}
										<!-- Underlined on hover like a post's display name: at the default offset, since
												the title's own (4px) falls below its clipped line. -->
										<Item.Title class="line-clamp-none flex w-full min-w-0 items-center gap-0">
											<span class="min-w-0 truncate">
												{#if row.url}
													<a
														href={row.url}
														target="_blank"
														rel="noopener noreferrer"
														class="rounded-sm underline-offset-auto hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none"
													>
														<EmojiText text={row.title} />
													</a>
												{:else}
													<EmojiText text={row.title} />
												{/if}
											</span>
											<!-- Outside the clipped line, so it stays when that is cut short. -->
											{#if row.titleIcon}
												<TextIcon icon={row.titleIcon} class="shrink-0" />
											{/if}
										</Item.Title>
									{/if}
									{#if row.description}
										<!-- Its links look as `RichSpans` sets them, not as Item.Description does. -->
										<Item.Description
											class="break-words [&>a]:no-underline [&>a]:underline-offset-2 [&>a:hover]:text-info [&>a:hover]:underline"
										>
											<RichSpans spans={row.description} />
										</Item.Description>
									{/if}
								</Item.Content>
							{:else}
								<!-- Keeps the actions at the end when there is no text. -->
								<div class="flex-1"></div>
							{/if}
							{#if row.actions.length > 0}
								<!-- In a narrow list the actions take a line of their own, below the text. -->
								<Item.Actions class="flex-wrap @max-[18rem]:basis-full">
									{#each row.actions as action, index (index)}
										<Button
											variant="outline"
											size="xs"
											href={action.url}
											target="_blank"
											rel="noopener noreferrer"
										>
											<EmojiText text={action.label} />
											<ArrowUpRight aria-hidden="true" data-icon="inline-end" />
										</Button>
									{/each}
								</Item.Actions>
							{/if}
						</Item.Root>
					</div>
				{/each}
			</Item.Group>
		</ScrollArea>
	{/snippet}
</LiveBody>
