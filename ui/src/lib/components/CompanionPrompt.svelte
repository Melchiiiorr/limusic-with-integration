<script lang="ts">
	// "Allow <app> to control Limusic?": an app asked for access (src-tauri/src/companion/auth.rs)
	// and waits thirty seconds for the answer. Wherever the user is in the app: Rust brings the
	// window forward. Closing it is a no. The code is the one the app shows, so the user can tell
	// it is the one they are setting up.
	import { onMount } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PlugSocketIcon } from '@hugeicons/core-free-icons';
	import * as AlertDialog from '$lib/components/ui/alert-dialog';
	import { answerCompanion, companion, loadCompanion, onCompanionStatus } from '$lib/companion.svelte';
	import { toast } from '$lib/player.svelte';
	import { t } from '$lib/i18n.svelte';

	const request = $derived(companion.status?.requests[0] ?? null);

	// Kept while the dialog animates out, so the name doesn't blank under it.
	let name = $state('');
	let code = $state('');
	$effect(() => {
		if (request) ({ appName: name, code } = request);
	});

	onMount(() => {
		const unlisten = onCompanionStatus();
		// One may already be waiting: the window can open after the request came in.
		loadCompanion().catch((e) => console.warn('companion status', e));
		return () => void unlisten.then((stop) => stop());
	});

	function answer(allow: boolean) {
		const asked = request;
		if (!asked || !companion.status) return;
		companion.status.requests = companion.status.requests.filter((r) => r.id !== asked.id);
		answerCompanion(asked.id, allow)
			.then((heard) => {
				if (allow && !heard) toast.error(t('settings.integrations.request_expired'));
			})
			.catch((e) => toast.error(String(e)));
	}
</script>

<AlertDialog.Root bind:open={() => !!request, (open) => !open && answer(false)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Media class="text-muted-foreground">
				<HugeiconsIcon icon={PlugSocketIcon} />
			</AlertDialog.Media>
			<AlertDialog.Title>{t('settings.integrations.request_title', { name })}</AlertDialog.Title>
			<AlertDialog.Description>{t('settings.integrations.request_message')}</AlertDialog.Description>
		</AlertDialog.Header>
		<p class="text-center font-mono text-3xl font-semibold tracking-[0.3em]">{code}</p>
		<AlertDialog.Footer>
			<AlertDialog.Cancel onclick={() => answer(false)}>
				{t('settings.integrations.deny')}
			</AlertDialog.Cancel>
			<AlertDialog.Action onclick={() => answer(true)}>
				{t('settings.integrations.allow')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
