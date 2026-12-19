<script lang="ts">
	import type { ShareScope } from '#entities/tracking/types.ts';

	let { options, selected, onToggle }: {
		options: { id: ShareScope; title: string; hint: string }[];
		selected: ShareScope[];
		onToggle: (id: ShareScope) => void;
	} = $props();
</script>

{#each options as option (option.id)}
	{@const checked = selected.includes(option.id)}
	<label class:checked>
		<input type="checkbox" {checked} disabled={checked && selected.length === 1} onchange={() => onToggle(option.id)}/>
		<span><strong>{option.title}</strong><small class="muted">{option.hint}</small></span>
	</label>
{/each}
<small class="muted">Choose at least one item to share.</small>

<style>
	label { display: flex; align-items: center; gap: 14px; padding: 14px; background: var(--surface); border-radius: 16px; cursor: pointer; }
	.checked { background: var(--lilac); }
	small { display: block; font-size: .88rem; }
</style>
