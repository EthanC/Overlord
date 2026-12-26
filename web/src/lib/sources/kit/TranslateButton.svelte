<!--
	The button of a post that came with a translation: it switches the post between its
	translations and its texts as they were written (`translated.svelte.ts`), its own text and
	its quoted posts' together. Only such a post has one, and only while the dashboard translates posts. Its name is what a press shows, "Show
	original" or "Show translation"; its tooltip also says, while the translations show, what
	they were translated from ("Translated from Japanese · Show original"): nothing else in the
	post says so. Being a button, a click on it does not open the post.
-->
<script lang="ts">
	import Languages from '@lucide/svelte/icons/languages';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { cn } from '#lib/utils.ts';
	import { useTranslation } from './translated.svelte.ts';
	import { translateHint, type ShownTranslation } from './translation';

	interface Props {
		/** The translations the post came with (`postTranslations`); not empty. */
		translations: readonly ShownTranslation[];
		class?: string;
	}

	let { translations, class: className }: Props = $props();

	/** Which text the post shows. */
	const post = useTranslation();
</script>

<SimpleTooltip content={translateHint(post.shown, translations)} onclick={() => post.toggle()}>
	{#snippet child({ props })}
		<Button
			{...props}
			variant="ghost"
			size="icon-xs"
			class={cn('text-muted-foreground', className)}
			aria-label={post.shown ? 'Show original' : 'Show translation'}
		>
			<Languages aria-hidden="true" />
		</Button>
	{/snippet}
</SimpleTooltip>
