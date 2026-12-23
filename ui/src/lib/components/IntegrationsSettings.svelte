<script lang="ts">
	// The Integrations tab: the local server programs made for YouTube Music Desktop App control
	// Limusic through (src-tauri/src/companion), and the apps the user let in.
	import { onMount, type Snippet } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PlugSocketIcon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { Switch } from '$lib/components/ui/switch';
	import {
		allowNewApps,
		companion,
		loadCompanion,
		revokeCompanion,
		setCompanionEnabled
	} from '$lib/companion.svelte';
	import { toast } from '$lib/player.svelte';
	import { t } from '$lib/i18n.svelte';

	const GROUP = 'mb-7 last:mb-1';
	const LABEL =
		'mb-2 px-1 text-[11px] font-semibold uppercase tracking-[0.08em] text-muted-foreground';
	const CARD = 'divide-y divide-border/60 overflow-hidden rounded-xl border bg-card';

	const status = $derived(companion.status);
	let busy = $state(false);

	onMount(() => run(loadCompanion()));

	// Counted here from what Rust said last, which is told again when the switch goes off.
	let now = $state(Date.now());
	const until = $derived(status?.allowNewSecs ? Date.now() + status.allowNewSecs * 1000 : null);
	const left = $derived(until ? Math.max(0, Math.ceil((until - now) / 1000)) : 0);
	const countdown = $derived(`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`);
	$effect(() => {
		if (!until) return;
		now = Date.now();
		const id = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(id);
	});

	async function run(work: Promise<unknown>) {
		busy = true;
		try {
			await work;
		} catch (e) {
			toast.error(String(e));
			// A switch that failed goes back to what is true.
			await loadCompanion().catch(() => {});
		} finally {
			busy = false;
		}
	}
</script>

{#snippet row(o: { title: string; desc: string; control: Snippet })}
	<div data-setting-row class="flex items-center justify-between gap-4 px-4 py-3.5">
		<div class="min-w-0">
			<p class="text-sm font-medium">{o.title}</p>
			<p class="mt-0.5 text-xs leading-relaxed text-muted-foreground">{o.desc}</p>
		</div>
		<div class="shrink-0">{@render o.control()}</div>
	</div>
{/snippet}

{#snippet serverSwitch()}
	<Switch
		checked={status?.enabled ?? false}
		disabled={!status || busy}
		aria-label={t('settings.integrations.server')}
		onCheckedChange={(on) => run(setCompanionEnabled(on))}
	/>
{/snippet}

{#snippet allowSwitch()}
	<div class="flex items-center gap-3">
		{#if left > 0}
			<span class="text-xs tabular-nums text-muted-foreground">{countdown}</span>
		{/if}
		<Switch
			checked={!!status?.allowNewSecs}
			disabled={!status?.running || busy}
			aria-label={t('settings.integrations.allow_new')}
			onCheckedChange={(on) => run(allowNewApps(on))}
		/>
	</div>
{/snippet}

<div class="relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden px-6 py-5">
	<section class={GROUP}>
		<div data-settings-card class={CARD}>
			{@render row({ title: t('settings.integrations.server'), desc: t('settings.integrations.server_hint'), control: serverSwitch })}
			{#if status?.enabled && status.error}
				<div class="flex items-center justify-between gap-4 px-4 py-3.5" role="alert">
					<p class="min-w-0 text-xs leading-relaxed text-destructive">
						{status.error === 'port_in_use'
							? t('settings.integrations.port_in_use', { port: status.port })
							: t('settings.integrations.start_failed', { error: status.error })}
					</p>
					<Button size="sm" variant="outline" disabled={busy} onclick={() => run(setCompanionEnabled(true))}>
						{t('common.try_again')}
					</Button>
				</div>
			{/if}
			{@render row({ title: t('settings.integrations.allow_new'), desc: t('settings.integrations.allow_new_hint'), control: allowSwitch })}
		</div>
	</section>

	<section class={GROUP}>
		<h3 class={LABEL}>{t('settings.integrations.apps')}</h3>
		<div data-settings-card class={CARD}>
			{#each status?.apps ?? [] as app (app.id)}
				<div class="flex items-center gap-3 px-4 py-3">
					<HugeiconsIcon icon={PlugSocketIcon} class="size-5 shrink-0 text-muted-foreground" />
					<div class="min-w-0 flex-1">
						<p class="truncate text-sm font-medium">{app.appName}</p>
						<p class="truncate text-xs text-muted-foreground">{app.appId} · {app.appVersion}</p>
					</div>
					<Button size="sm" variant="outline" disabled={busy} onclick={() => run(revokeCompanion(app.id))}>
						{t('settings.integrations.revoke')}
					</Button>
				</div>
			{:else}
				<p class="px-4 py-3.5 text-xs leading-relaxed text-muted-foreground">
					{t('settings.integrations.no_apps')}
				</p>
			{/each}
		</div>
	</section>
</div>
