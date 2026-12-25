<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import { t, symptomLabel } from '#shared/i18n/index.ts';
	import type { Symptom, SymptomCategory } from '#entities/tracking/types.ts';

	let { catalog, symptoms = $bindable(), disabled, locale }: {
		catalog: Symptom[]; symptoms: string[]; disabled: boolean; locale: string;
	} = $props();

	const order: SymptomCategory[] = ['pain', 'mood', 'energy', 'discharge', 'sleep', 'digestion', 'skin', 'sex_contraception', 'other'];
	const groups = $derived(order.map(category => ({
		category,
		items: catalog.filter(s => !s.retired && s.category === category).sort((a,b) => a.sort - b.sort)
	})).filter(g => g.items.length));

	function toggle(key: string) {
		symptoms = symptoms.includes(key) ? symptoms.filter(k => k !== key) : [...symptoms, key];
	}
</script>

{#if groups.length}
	<section>
		<h2>{t('log.symptoms', undefined, locale)}</h2>
		{#each groups as group (group.category)}
			<h3>{t(`category.${group.category}`, undefined, locale)}</h3>
			<div class="chips">
				{#each group.items as item (item.key)}
					{@const selected = symptoms.includes(item.key)}
					<button type="button" class="chip" aria-pressed={selected} {disabled} onclick={() => toggle(item.key)}>
						{#if selected}<Check size={15}/>{/if}
						{symptomLabel(item.key, locale)}
					</button>
				{/each}
			</div>
		{/each}
	</section>
{/if}

<style>
	h3 { margin: 18px 0 9px; color: var(--muted); font-size: .95rem; font-weight: 550; }
</style>
