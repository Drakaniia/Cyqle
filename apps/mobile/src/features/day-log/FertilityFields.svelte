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
				value={tempDraft}
				oninput={(e) => tempDraft = e.currentTarget.value}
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
	.group, .field-sm { display: flex; flex-direction: column; gap: 10px; }
	.bbt-row { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 10px; }
	.field-sm { gap: 4px; font-size: .9rem; color: var(--muted); }
	.check-row { display: flex; align-items: center; gap: 10px; min-height: 44px; font-size: .95rem; cursor: pointer; }
</style>
