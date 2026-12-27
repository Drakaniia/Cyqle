<script lang="ts">
	import '../app.css';
	import { initAppearance } from '#shared/lib/appearance.svelte.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	initAppearance();
</script>

{@render children()}
