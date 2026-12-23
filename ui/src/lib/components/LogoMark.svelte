<script module lang="ts">
	// This fork's logo, the bars of `src-tauri/icons/icon.svg`, in a 200x200 viewport.
	export const BARS =
		'M22 80a10 10 0 0 1 20 0v40a10 10 0 0 1-20 0zM56 53a10 10 0 0 1 20 0v94a10 10 0 0 1-20 0zM90 30a10 10 0 0 1 20 0v140a10 10 0 0 1-20 0zM124 65a10 10 0 0 1 20 0v70a10 10 0 0 1-20 0zM158 86a10 10 0 0 1 20 0v28a10 10 0 0 1-20 0z';
</script>

<script lang="ts">
	// The logo in one colour (`currentColor`), for cover placeholders: inline so it takes a theme
	// token, which an <img> of the favicon can't.
	let { class: className = '' }: { class?: string } = $props();
</script>

<svg viewBox="0 0 200 200" fill="currentColor" aria-hidden="true" class={className}>
	<path d={BARS} />
</svg>
