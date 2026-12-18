<script lang="ts">
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { tempBounds } from '#shared/lib/temperature.ts';
	import type { Mucus, Temperature, TestResult } from '#entities/tracking/types.ts';

	let {
		unit,
		locale = 'en',
		disabled = false,
		tempDraft = $bindable(''),
		timeDraft = $bindable(''),
		disturbed = $bindable(false),
		lhResult = $bindable<TestResult | null>(null),
		pregResult = $bindable<TestResult | null>(null),
		mucus = $bindable<Mucus | null>(null)
	}: {
		unit: Temperature;
		locale?: string;
		disabled?: boolean;
		tempDraft: string;
		timeDraft: string;
		disturbed: boolean;
		lhResult: TestResult | null;
		pregResult: TestResult | null;
		mucus: Mucus | null;
	} = $props();

	const bounds = $derived(tempBounds(unit));

	const lhOptions: { value: TestResult | null; key: MessageKey }[] = [
		{ value: null, key: 'log.test.none' },
		{ value: 'negative', key: 'log.test.negative' },
		{ value: 'positive', key: 'log.test.positive' },
		{ value: 'peak', key: 'log.test.peak' }
	];

	const pregOptions: { value: TestResult | null; key: MessageKey }[] = [
		{ value: null, key: 'log.test.none' },
		{ value: 'negative', key: 'log.test.negative' },
		{ value: 'faint', key: 'log.test.faint' },
		{ value: 'positive', key: 'log.test.positive' },
		{ value: 'invalid', key: 'log.test.invalid' }
	];

	const mucusOptions: { value: Mucus | null; key: MessageKey }[] = [
		{ value: null, key: 'log.mucus.none' },
		{ value: 'dry', key: 'log.mucus.dry' },
		{ value: 'sticky', key: 'log.mucus.sticky' },
		{ value: 'creamy', key: 'log.mucus.creamy' },
		{ value: 'watery', key: 'log.mucus.watery' },
		{ value: 'egg_white', key: 'log.mucus.egg_white' }
	];
</script>

<div class="group">
	<h2>{t('log.bbt', undefined, locale)}</h2>
	<div class="bbt-row">
		<label class="field-sm">
			<span>{t('log.bbtTemp', { unit: `°${unit.toUpperCase()}` }, locale)}</span>
			<input
				type="number"
				inputmode="decimal"
				step={bounds.step}
				min={bounds.min}
				max={bounds.max}
				placeholder={bounds.placeholder}
				{disabled}
				bind:value={tempDraft}
			/>
		</label>
		<label class="field-sm">
			<span>{t('log.bbtTime', undefined, locale)}</span>
			<input type="time" {disabled} bind:value={timeDraft} />
		</label>
	</div>
	<label class="check-row">
		<input type="checkbox" {disabled} bind:checked={disturbed} />
		<span>{t('log.bbtDisturbed', undefined, locale)}</span>
	</label>
</div>

<div class="group">
	<h2>{t('log.lh', undefined, locale)}</h2>
	<div class="chips" role="group" aria-label={t('log.lh', undefined, locale)}>
		{#each lhOptions as opt (opt.key)}
			<button
				type="button"
				class="chip"
				aria-pressed={lhResult === opt.value}
				{disabled}
				onclick={() => (lhResult = opt.value)}
			>
				{t(opt.key, undefined, locale)}
			</button>
		{/each}
	</div>
</div>

<div class="group">
	<h2>{t('log.pregnancyTest', undefined, locale)}</h2>
	<div class="chips" role="group" aria-label={t('log.pregnancyTest', undefined, locale)}>
		{#each pregOptions as opt (opt.key)}
			<button
				type="button"
				class="chip"
				aria-pressed={pregResult === opt.value}
				{disabled}
				onclick={() => (pregResult = opt.value)}
			>
				{t(opt.key, undefined, locale)}
			</button>
		{/each}
	</div>
</div>

<div class="group">
	<h2>{t('log.mucus', undefined, locale)}</h2>
	<div class="chips" role="group" aria-label={t('log.mucus', undefined, locale)}>
		{#each mucusOptions as opt (opt.key)}
			<button
				type="button"
				class="chip"
				aria-pressed={mucus === opt.value}
				{disabled}
				onclick={() => (mucus = opt.value)}
			>
				{t(opt.key, undefined, locale)}
			</button>
		{/each}
	</div>
</div>

<style>
	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	h2 {
		margin: 0;
		font-size: 1rem;
		font-weight: 700;
	}
	.bbt-row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px;
	}
	.field-sm {
		display: flex;
		flex-direction: column;
		gap: 4px;
		font-size: 0.88rem;
		font-weight: 600;
		color: var(--muted);
	}
	.field-sm input {
		box-sizing: border-box;
		width: 100%;
		min-height: 44px;
		padding: 0 12px;
		border-radius: 12px;
		border: 1.5px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--surface);
		color: var(--text);
		font-family: inherit;
	}
	.check-row {
		display: flex;
		align-items: center;
		gap: 10px;
		min-height: 44px;
		font-size: 0.92rem;
		cursor: pointer;
	}
	.check-row input {
		width: 20px;
		height: 20px;
		accent-color: var(--accent);
		cursor: pointer;
	}
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}
	.chip {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1.5px solid transparent;
		background: var(--surface);
		color: var(--text);
		font-size: 0.92rem;
		font-weight: 500;
		transition:
			transform 110ms var(--ease-out),
			border-color 120ms ease,
			background-color 120ms ease;
	}
	.chip:active:not(:disabled) {
		transform: scale(0.97);
	}
	.chip[aria-pressed='true'] {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 14%, var(--surface));
		font-weight: 600;
	}
	@media (prefers-reduced-motion: reduce) {
		.chip:active:not(:disabled) {
			transform: none;
		}
	}
</style>
