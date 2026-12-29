<script lang="ts">
	// The search field on the titlebar, for whoever wants it at hand on every page instead of on Home
	// alone (Settings > Appearance > Layout). The same field and rows as Home's.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Search01Icon } from '@hugeicons/core-free-icons';
	import SearchSuggest from './SearchSuggest.svelte';
	import { t } from '$lib/i18n.svelte';

	let query = $state('');

	function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!query.trim()) return;
		goto(`/search?${new URLSearchParams({ q: query })}`);
		query = '';
	}
</script>

<!-- What the field leaves free on either side still drags the window. -->
<div data-tauri-drag-region class="flex h-full min-w-0 flex-1 items-center justify-center px-3">
	<form class="relative w-full max-w-md" role="search" onsubmit={submit}>
		<HugeiconsIcon
			icon={Search01Icon}
			class="pointer-events-none absolute top-1/2 left-2.5 z-10 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
		/>
		<SearchSuggest
			bind:value={query}
			placeholder={t('common.search')}
			inputClass="h-7 rounded-full pl-8 text-xs md:text-xs"
			panelClass="inset-x-0 mx-auto w-[26rem] max-w-[calc(100vw-2rem)]"
			onpick={() => (query = '')}
		/>
	</form>
</div>
