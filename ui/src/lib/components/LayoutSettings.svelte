<script lang="ts">
	// Settings > Appearance > Layout: where the search field, the sidebar and the player bar sit. The
	// miniature is the window: clicking a piece moves it to its other place, and so do the choices
	// beside it, for the keyboard and for whoever would rather read.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowTurnBackwardIcon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { t, type TranslationKey } from '$lib/i18n.svelte';
	import { appearance, setAppearance } from '$lib/theme.svelte';

	type Key = 'layoutSearch' | 'layoutSidebar' | 'layoutPlayer';
	// The default first: the pair is what the row offers, in that order.
	const PIECES: { key: Key; title: TranslationKey; places: [string, TranslationKey][] }[] = [
		{
			key: 'layoutSearch',
			title: 'settings.layout.search',
			places: [
				['home', 'settings.layout.on_home'],
				['titlebar', 'settings.layout.titlebar']
			]
		},
		{
			key: 'layoutSidebar',
			title: 'settings.layout.sidebar',
			places: [
				['left', 'settings.layout.left'],
				['right', 'settings.layout.right']
			]
		},
		{
			key: 'layoutPlayer',
			title: 'settings.layout.player',
			places: [
				['bottom', 'settings.layout.bottom'],
				['top', 'settings.layout.top']
			]
		}
	];

	const isDefault = $derived(PIECES.every((p) => appearance[p.key] === p.places[0][0]));
	const set = (key: Key, place: string) => setAppearance({ [key]: place });
	const swap = ({ key, places }: (typeof PIECES)[number]) =>
		set(key, places.find(([place]) => place !== appearance[key])![0]);

	// Each piece's box in the miniature, in percent of it.
	const box = (left: number, top: number, width: number, height: number) =>
		`left:${left}%;top:${top}%;width:${width}%;height:${height}%`;
	const BAR = 17;
	const TITLE = 10;
	const railRight = $derived(appearance.layoutSidebar === 'right');
	const barTop = $derived(appearance.layoutPlayer === 'top');
	const pageTop = $derived(barTop ? TITLE + BAR : TITLE);
	const pageLeft = $derived(railRight ? 0 : 24);
	const boxes = $derived({
		layoutSearch:
			appearance.layoutSearch === 'titlebar'
				? box(33, 2.2, 34, 5.6)
				: box(pageLeft + 46, pageTop + 5, 26, 6.5),
		layoutSidebar: box(railRight ? 76 : 0, pageTop, 24, 100 - TITLE - BAR),
		layoutPlayer: box(0, barTop ? TITLE : 100 - BAR, 100, BAR)
	});
	const MOVES = 'transition-all duration-300 ease-out motion-reduce:transition-none';
	const PIECE = `absolute cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring ${MOVES}`;
</script>

{#snippet line(cls: string)}<span class="block rounded-full {cls}"></span>{/snippet}

<section class="mb-7">
	<h3
		class="mb-2 px-1 text-[11px] font-semibold tracking-[0.08em] text-muted-foreground uppercase"
	>
		{t('settings.sections.layout')}
	</h3>
	<div data-settings-card class="overflow-hidden rounded-xl border bg-card">
		<div class="flex flex-col items-center gap-3 border-b border-border/60 bg-muted/30 px-4 py-5">
			<div
				class="relative aspect-[16/10] w-full max-w-sm overflow-hidden rounded-lg border bg-background shadow-lg"
			>
				<div
					class="absolute inset-x-0 top-0 flex items-center justify-between border-b bg-background px-[2.5%]"
					style="height:{TITLE}%"
				>
					<span class="h-1.5 w-1.5 rounded-full bg-foreground/50"></span>
					<span class="flex gap-1">
						{#each Array(3)}<span class="h-1.5 w-1.5 rounded-full bg-foreground/20"></span>{/each}
					</span>
				</div>

				<div
					class="absolute flex flex-col gap-[7%] px-[3%] pt-[3.4%] {MOVES}"
					style={box(pageLeft, pageTop, 76, 100 - TITLE - BAR)}
					aria-hidden="true"
				>
					{@render line('h-2.5 w-2/5 bg-foreground/50')}
					{#each Array(2)}
						<span class="flex flex-1 flex-col gap-1.5">
							{@render line('h-1.5 w-1/5 bg-foreground/25')}
							<span class="grid flex-1 grid-cols-4 gap-1.5">
								{#each Array(4)}<span class="rounded bg-foreground/10"></span>{/each}
							</span>
						</span>
					{/each}
					<span class="h-[4%]"></span>
				</div>

				{#each PIECES as piece (piece.key)}
					<button
						type="button"
						onclick={() => swap(piece)}
						title={t('settings.layout.move', { piece: t(piece.title) })}
						aria-label={t('settings.layout.move', { piece: t(piece.title) })}
						style={boxes[piece.key]}
						class="{PIECE} {piece.key === 'layoutSearch'
							? 'rounded-full border border-primary/60 bg-primary/25 hover:bg-primary/45'
							: piece.key === 'layoutSidebar'
								? `border-primary/40 bg-primary/10 hover:bg-primary/20 ${railRight ? 'border-l' : 'border-r'}`
								: `border-primary/40 bg-primary/15 hover:bg-primary/25 ${barTop ? 'border-b' : 'border-t'}`}"
					>
						{#if piece.key === 'layoutSidebar'}
							<span class="flex h-full flex-col gap-1.5 px-[14%] pt-[16%]">
								{@render line('h-1.5 w-3/5 bg-foreground/50')}
								{#each Array(4)}{@render line('h-1.5 w-full bg-foreground/20')}{/each}
							</span>
						{:else if piece.key === 'layoutPlayer'}
							<span class="flex h-full items-center gap-[2%] px-[2.5%]">
								<span class="aspect-square h-3/5 rounded bg-foreground/25"></span>
								<span class="flex w-[14%] flex-col gap-1">
									{@render line('h-1.5 w-full bg-foreground/50')}
									{@render line('h-1 w-3/5 bg-foreground/25')}
								</span>
								<span class="mx-auto h-1 w-2/5 rounded-full bg-foreground/20">
									<span class="block h-full w-1/3 rounded-full bg-primary"></span>
								</span>
								{@render line('h-1.5 w-[12%] bg-foreground/20')}
							</span>
						{/if}
					</button>
				{/each}
			</div>
			<p class="text-center text-xs text-muted-foreground">{t('settings.layout.hint')}</p>
		</div>

		{#each PIECES as { key, title, places } (key)}
			<div class="flex items-center justify-between gap-4 border-b border-border/60 px-4 py-3">
				<span class="min-w-0 text-sm font-medium">{t(title)}</span>
				<div class="inline-flex shrink-0 rounded-lg bg-muted p-0.5" role="group" aria-label={t(title)}>
					{#each places as [place, label] (place)}
						<button
							type="button"
							onclick={() => set(key, place)}
							aria-pressed={appearance[key] === place}
							class="cursor-pointer rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors {appearance[
								key
							] === place
								? 'bg-background text-foreground shadow-sm'
								: 'text-muted-foreground hover:text-foreground'}"
						>
							{t(label)}
						</button>
					{/each}
				</div>
			</div>
		{/each}
		<div class="flex justify-end px-4 py-2.5">
			<Button
				variant="ghost"
				size="sm"
				disabled={isDefault}
				onclick={() => PIECES.forEach((p) => set(p.key, p.places[0][0]))}
			>
				<HugeiconsIcon icon={ArrowTurnBackwardIcon} size={15} strokeWidth={2} />
				{t('common.reset')}
			</Button>
		</div>
	</div>
</section>
