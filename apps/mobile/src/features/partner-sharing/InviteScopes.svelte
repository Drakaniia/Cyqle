<script lang="ts">
	import type { ShareScope } from '#entities/tracking/types.ts';
	import { t } from '#shared/i18n/index.ts';

	let {
		options,
		selected,
		locale = 'en',
		onToggle
	}: {
		options: { id: ShareScope; title: string; hint: string }[];
		selected: ShareScope[];
		locale?: string;
		onToggle: (id: ShareScope) => void;
	} = $props();
</script>

<div class="scopes">
	{#each options as option (option.id)}
		{@const checked = selected.includes(option.id)}
		<label class:checked>
			<input
				type="checkbox"
				{checked}
				disabled={checked && selected.length === 1}
				onchange={() => onToggle(option.id)}
			/>
			<span>
				<strong>{option.title}</strong>
				<small class="muted">{option.hint}</small>
			</span>
		</label>
	{/each}
</div>
<small class="muted">{t('partner.minOneScope', undefined, locale)}</small>

<style>
	.scopes { display: grid; gap: 8px; }
	label {
		display: flex;
		align-items: center;
		gap: 14px;
		min-height: 52px;
		padding: 12px 14px;
		background: var(--surface);
		border-radius: 16px;
		cursor: pointer;
		transition: background-color 140ms var(--ease-out);
	}
	.checked { background: var(--lilac); }
	small { display: block; font-size: 0.88rem; }
</style>
