<script lang="ts">
	import Sheet from '#shared/ui/Sheet.svelte';
	import { t } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Me, Temperature } from '#entities/tracking/types.ts';

	let {
		open,
		me,
		locale = 'en',
		onClose,
		onSaved
	}: {
		open: boolean;
		me: Me | null;
		locale?: string;
		onClose: () => void;
		onSaved: () => void;
	} = $props();

	const lutealOptions = [10, 11, 12, 13, 14, 15, 16];

	let unit = $state<Temperature>('c');
	let luteal = $state<number | null>(null);
	let busy = $state(false);

	$effect(() => {
		if (open) {
			unit = me?.units.temperature ?? 'c';
			luteal = me?.luteal_length ?? null;
		}
	});


	async function save() {
		if (trackingStore.offline || busy) return;
		busy = true;
		const ok = await trackingStore.saveFertilitySettings(unit, luteal);
		busy = false;
		if (ok) {
			onSaved();
			onClose();
		}
	}
</script>

{#if open}
	<Sheet title={t('settings.title', undefined, locale)} {onClose}>
		<div class="group">
			<span class="label">{t('settings.tempUnit', undefined, locale)}</span>
			<div class="seg" role="group" aria-label={t('settings.tempUnit', undefined, locale)}>
				<button
					type="button"
					class="seg-btn"
					aria-pressed={unit === 'c'}
					disabled={trackingStore.offline}
					onclick={() => (unit = 'c')}
				>
					°C
				</button>
				<button
					type="button"
					class="seg-btn"
					aria-pressed={unit === 'f'}
					disabled={trackingStore.offline}
					onclick={() => (unit = 'f')}
				>
					°F
				</button>
			</div>
		</div>

		<div class="group">
			<label class="label" for="luteal-select">{t('settings.luteal', undefined, locale)}</label>
			<p class="muted hint">{t('settings.lutealHint', undefined, locale)}</p>
			<select
				id="luteal-select"
				class="select"
				disabled={trackingStore.offline}
				value={luteal === null ? '' : String(luteal)}
				onchange={(e) => {
					const v = e.currentTarget.value;
					luteal = v === '' ? null : Number(v);
				}}
			>
				<option value="">{t('settings.lutealAuto', undefined, locale)}</option>
				{#each lutealOptions as days (days)}
					<option value={String(days)}>{t('settings.lutealDays', { days }, locale)}</option>
				{/each}
			</select>
		</div>

		{#if trackingStore.error}
			<p class="error" role="alert">{trackingStore.error}</p>
		{/if}

		<button
			type="button"
			class="btn primary"
			disabled={busy || trackingStore.offline}
			onclick={save}
		>
			{busy ? t('settings.saving', undefined, locale) : t('settings.save', undefined, locale)}
		</button>
	</Sheet>
{/if}

<style>
	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.label {
		font-weight: 700;
		font-size: 0.96rem;
	}
	.hint {
		margin: 0;
		font-size: 0.88rem;
	}
	.seg {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 8px;
	}
	.seg-btn {
		min-height: 44px;
		border-radius: 16px;
		border: 1.5px solid transparent;
		background: var(--surface);
		color: var(--text);
		font-weight: 600;
		transition:
			transform 110ms var(--ease-out),
			border-color 120ms ease;
	}
	.seg-btn:active:not(:disabled) {
		transform: scale(0.97);
	}
	.seg-btn[aria-pressed='true'] {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 9%, var(--bg));
	}
	.select {
		min-height: 54px;
		padding: 0 14px;
		border-radius: 16px;
		border: 1px solid var(--line);
		background: var(--surface);
		color: var(--text);
		font: inherit;
		cursor: pointer;
	}
	@media (prefers-reduced-motion: reduce) {
		.seg-btn:active:not(:disabled) {
			transform: none;
		}
	}
</style>
