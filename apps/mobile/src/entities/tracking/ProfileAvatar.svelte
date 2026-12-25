<script lang="ts">
	import Bloom from '#shared/ui/Bloom.svelte';
	import type { Avatar } from './types.ts';

	let { avatar = 'lavender', photo, size = 64 }: {
		avatar?: Avatar;
		photo?: string | null;
		size?: number;
	} = $props();

	const colors = { lavender: '#ac97f6', rose: '#ff90b3', mint: '#68cfac', sky: '#76cce9' };
</script>

{#if photo}
	<img src={`data:image/jpeg;base64,${photo}`} alt="" width={size} height={size} />
{:else}
	<Bloom {size} color={colors[avatar]} />
{/if}

<style>
	img { border-radius: 50%; object-fit: cover; }
</style>
