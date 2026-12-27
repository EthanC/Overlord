<!--
	Renders an `XPost` (payload type generated from server/src/sources/x/post.rs), the payload of
	every X source: a post (`kit/Post.svelte`) with X's counts. Each X source points at this
	component from its own `sources/<id>/index.ts`. In a widget whose `highlight_matches` option
	is on (X Search offers it), the words its feed's search found the post by are marked. A post
	X sent its translation with shows that in place of its text while the dashboard translates
	posts. A post whose cashtag names an asset shows its stock card unless the widget's
	`stock_cards` option is off. A post of a campaign that has a like animation plays it on its
	likes. A post of a thread its feed shows as one post is laid out by
	its place in it (`thread`).
-->
<script lang="ts">
	import Bookmark from '@lucide/svelte/icons/bookmark';
	import ChartNoAxesColumn from '@lucide/svelte/icons/chart-no-axes-column';
	import Heart from '@lucide/svelte/icons/heart';
	import MessageCircle from '@lucide/svelte/icons/message-circle';
	import Repeat2 from '@lucide/svelte/icons/repeat-2';

	import type { XPost } from '#lib/api/bindings/XPost.ts';
	import { termMatcher } from '../kit/match';
	import { feedAnimation } from '../kit/metric-animation';
	import Post from '../kit/Post.svelte';
	import type { PostMetric } from '../kit/post';
	import type { SourceItemProps } from '../types';

	let { item, payload, feed, options, thread }: SourceItemProps<XPost> = $props();

	/** One matcher a feed, shared by its rows (`termMatcher` keeps it). */
	const highlight = $derived(options.highlight_matches ? termMatcher(feed.match_terms) : undefined);

	/** Bookmarks, then views, go first where the post is too narrow for all five. */
	const metrics = $derived.by((): PostMetric[] => {
		const { replies, reposts, quotes, likes, views, bookmarks } = payload.metrics;
		return [
			{ icon: MessageCircle, value: replies, label: 'replies', singular: 'reply' },
			// A quote is a repost with a comment; X counts them apart, its own page together.
			{ icon: Repeat2, value: reposts + quotes, label: 'reposts', singular: 'repost' },
			{
				icon: Heart,
				value: likes,
				label: 'likes',
				singular: 'like',
				animation: feedAnimation(payload.like_animation)
			},
			// X reports no views for old posts.
			...(views === undefined
				? []
				: [
						{
							icon: ChartNoAxesColumn,
							value: views,
							label: 'views',
							singular: 'view',
							drop: 'second'
						} as const
					]),
			{
				icon: Bookmark,
				value: bookmarks,
				label: 'bookmarks',
				singular: 'bookmark',
				drop: 'first'
			}
		];
	});
</script>

<Post {item} post={payload} {metrics} {highlight} stocks={options.stock_cards} {thread} />
