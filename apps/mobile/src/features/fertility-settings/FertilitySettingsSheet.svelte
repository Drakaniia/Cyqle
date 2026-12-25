<script lang="ts">
	import { untrack } from 'svelte';
	import { t } from '#shared/i18n/index.ts';
	import type { Me, Temperature } from '#entities/tracking/types.ts';
	import SettingsForm from '#shared/ui/SettingsForm.svelte';

	let {
		open,
		me,
		signedIn,
		locale = 'en',
		onClose,
		onSaved
	}: {
		open: boolean;
		me: Me | null;
		signedIn: boolean;
		locale?: string;
		onClose: () => void;
		onSaved: () => void;
	} = $props();

	const lutealOptions = [10, 11, 12, 13, 14, 15, 16];
	let unit = $state<Temperature>('c');
	let typical = $state<number | string | null>('');
	let luteal = $state<number | null>(null);

	$effect(() => {
		if (open) {
			untrack(() => {
				unit = me?.units.temperature ?? 'c';
				typical = me?.typical_cycle_length ?? '';
				luteal = me?.luteal_length ?? null;
			});
		}
	});

	const trimmedTypical = $derived(String(typical ?? '').trim());
	const parsedTypical = $derived(trimmedTypical === '' ? null : Number(trimmedTypical));
	const typicalInvalid = $derived(
		trimmedTypical !== '' &&
			(!Number.isInteger(parsedTypical) || parsedTypical! < 18 || parsedTypical! > 60)
	);

	const patch = $derived({
		units: { temperature: unit },
		typical_cycle_length: typicalInvalid ? null : parsedTypical,
		luteal_length: luteal
	});
</script>

{#if open}
	<SettingsForm
		title={t('settings.title', undefined, locale)}
		submitLabel={t('settings.save', undefined, locale)}
		{signedIn}
		{patch}
		disabled={typicalInvalid}
		{onSaved}
		{onClose}
	>
		<div class="group">
			<label class="label" for="typical-cycle-input">
				{t('settings.typical', undefined, locale)}
			</label>
			<p class="muted hint">{t('settings.typicalHint', undefined, locale)}</p>
			<input
				id="typical-cycle-input"
				type="number"
				inputmode="numeric"
				min="18"
				max="60"
				placeholder={t('settings.automatic', undefined, locale)}
				aria-invalid={typicalInvalid}
				bind:value={typical}
			/>
			{#if typicalInvalid}
				<p class="error" role="alert">{t('settings.typicalRange', undefined, locale)}</p>
			{/if}
		</div>

		<div class="group">
			<span class="label">{t('settings.tempUnit', undefined, locale)}</span>
			<div class="seg" role="group" aria-label={t('settings.tempUnit', undefined, locale)}>
				<button
					type="button"
					class="seg-btn"
					aria-pressed={unit === 'c'}
					onclick={() => (unit = 'c')}
				>
					°C
				</button>
				<button
					type="button"
					class="seg-btn"
					aria-pressed={unit === 'f'}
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
	</SettingsForm>
{/if}

<style>
	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.label {
		font-weight: 650;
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
		min-height: 48px;
		border-radius: 15px;
		border: 1.5px solid var(--line);
		background: var(--surface);
		color: var(--text);
		font-weight: 600;
		transition: border-color 140ms var(--ease-out), background-color 140ms var(--ease-out);
	}
	.seg-btn:active {
		transform: scale(0.98);
	}
	.seg-btn[aria-pressed='true'] {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 10%, var(--bg));
	}
</style>
