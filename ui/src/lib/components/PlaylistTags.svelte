<script lang="ts">
	// The playlists of yours that already hold the song playing, right above its title: a tag each,
	// opening its playlist, and a last one listing them all when they don't fit. In the player bar
	// there is a line's room and no more, so there it is their names. Nothing when it is in none, or
	// with the setting off (Settings > Appearance, `playlistTags`).
	import { untrack } from 'svelte';
	import { fade } from 'svelte/transition';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon, Playlist01Icon } from '@hugeicons/core-free-icons';
	import type { BrowseItem } from '$lib/api';
	import { hrefFor } from '$lib/browse';
	import { t } from '$lib/i18n.svelte';
	import { refreshSavedIndex, savedPlaylists } from '$lib/player.svelte';
	import { appearance } from '$lib/theme.svelte';
	import { thumb } from '$lib/thumb';
	import * as Popover from '$lib/components/ui/popover';

	let {
		videoId,
		bar = false,
		center = false,
		class: className = ''
	}: { videoId?: string; bar?: boolean; center?: boolean; class?: string } = $props();

	const playlists = $derived(
		appearance.playlistTags && videoId ? savedPlaylists(videoId) : []
	);
	const shown = $derived(playlists.slice(0, 2));
	const extra = $derived(playlists.length - shown.length);
	let open = $state(false);

	// A song added from Macro Deck or a phone is only known once the playlists are walked again. A
	// song change is the moment to ask, and an hour the least between two walks.
	$effect(() => {
		if (videoId && appearance.playlistTags) untrack(() => refreshSavedIndex(3600));
	});
</script>

{#snippet cover(pl: BrowseItem, size: string)}
	{#if pl.thumbnail}
		<img src={thumb(pl.thumbnail, 96)} alt="" class="{size} shrink-0 object-cover" />
	{:else}
		<span class="{size} flex shrink-0 items-center justify-center bg-muted text-muted-foreground">
			<HugeiconsIcon icon={Playlist01Icon} class="h-1/2 w-1/2" />
		</span>
	{/if}
{/snippet}

{#snippet all()}
	<Popover.Content
		side="top"
		align={center ? 'center' : 'start'}
		sideOffset={8}
		class="w-64 gap-0 overflow-hidden rounded-xl p-0"
	>
		<p class="px-3.5 pt-3 pb-1 text-[10px] font-semibold tracking-[0.14em] text-muted-foreground uppercase">
			{t('library.saved_in')}
		</p>
		<div class="max-h-64 overflow-y-auto px-1.5 pb-1.5">
			{#each playlists as pl (pl.id)}
				<a
					href={hrefFor(pl)}
					onclick={() => (open = false)}
					class="group/pl flex items-center gap-2.5 rounded-lg p-2 outline-none hover:bg-accent/10 focus-visible:bg-accent/10"
				>
					{@render cover(pl, 'h-9 w-9 rounded-md')}
					<span class="min-w-0 flex-1">
						<span class="block truncate text-sm font-medium">{pl.title}</span>
						{#if pl.subtitle}
							<span class="block truncate text-xs text-muted-foreground">{pl.subtitle}</span>
						{/if}
					</span>
					<HugeiconsIcon
						icon={ArrowRight01Icon}
						class="h-3.5 w-3.5 shrink-0 text-muted-foreground opacity-0 group-hover/pl:shown group-focus-visible/pl:shown"
					/>
				</a>
			{/each}
		</div>
	</Popover.Content>
{/snippet}

{#if playlists.length && bar}
	<Popover.Root bind:open>
		<Popover.Trigger
			class="flex max-w-full cursor-pointer items-center gap-1 text-[11px] leading-3.5 font-medium text-muted-foreground transition-colors hover:text-foreground {className}"
			aria-label={t('library.saved_in_many', { count: playlists.length })}
		>
			<HugeiconsIcon icon={Playlist01Icon} class="h-3 w-3 shrink-0" />
			<span class="truncate">{shown.map((pl) => pl.title).join(' · ')}</span>
			{#if extra > 0}<span class="shrink-0 tabular-nums">+{extra}</span>{/if}
		</Popover.Trigger>
		{@render all()}
	</Popover.Root>
{:else if playlists.length}
	{#key videoId}
		<div
			in:fade={{ duration: 200 }}
			class="flex min-w-0 items-center gap-1.5 {center ? 'justify-center' : ''} {className}"
		>
			{#each shown as pl (pl.id)}
				<a
					href={hrefFor(pl)}
					title={t('library.saved_in_one', { playlist: pl.title })}
					class="flex h-6 max-w-44 min-w-0 items-center gap-1.5 rounded-full bg-foreground/10 pr-2.5 pl-0.5 text-xs font-medium transition-colors outline-none hover:bg-foreground/20 focus-visible:ring-2 focus-visible:ring-ring"
				>
					{@render cover(pl, 'h-5 w-5 rounded-full')}
					<span class="truncate">{pl.title}</span>
				</a>
			{/each}
			{#if extra > 0}
				<Popover.Root bind:open>
					<Popover.Trigger
						class="flex h-6 shrink-0 cursor-pointer items-center rounded-full bg-foreground/10 px-2.5 text-xs font-medium tabular-nums transition-colors outline-none hover:bg-foreground/20 focus-visible:ring-2 focus-visible:ring-ring"
						aria-label={t('library.saved_in_many', { count: playlists.length })}
					>
						+{extra}
					</Popover.Trigger>
					{@render all()}
				</Popover.Root>
			{/if}
		</div>
	{/key}
{/if}
