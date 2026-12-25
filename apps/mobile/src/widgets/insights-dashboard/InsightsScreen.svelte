<script lang="ts">
	import { core, errorText } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Me } from '#entities/tracking/types.ts';
	import FileDown from '@lucide/svelte/icons/file-down';
	import Settings2 from '@lucide/svelte/icons/settings-2';
	import StatRings from './StatRings.svelte';
	import FlowMatrix from './FlowMatrix.svelte';
	import BbtChart from './BbtChart.svelte';
	import CycleLengthChart from './CycleLengthChart.svelte';
	import FlowAndSymptomCharts from './FlowAndSymptomCharts.svelte';
	import CycleHistoryList from '#features/cycle-history/CycleHistoryList.svelte';

	let {
		me,
		onOpenSettings
	}: {
		me: Me | null;
		onOpenSettings: () => void;
	} = $props();

	const tracking = $derived(trackingStore.data);
	const effectiveMe = $derived(tracking?.me ?? me);
	const locale = $derived(effectiveMe?.locale ?? 'en');
	const unit = $derived(effectiveMe?.units.temperature ?? 'c');
	const mode = $derived(tracking?.current_mode ?? 'period');

	let pdfBusy = $state(false);
	let pdfStatus = $state<string | null>(null);
	let pdfErr = $state<string | null>(null);

	async function exportPdf() {
		pdfBusy = true;
		pdfStatus = null;
		pdfErr = null;
		try {
			await core.exportDoctorPdf();
			pdfStatus = 'Clinician PDF ready to share.';
		} catch (e) {
			pdfErr = errorText(e);
		} finally {
			pdfBusy = false;
		}
	}

	const forecast = $derived(
		tracking?.prediction && typeof tracking.prediction === 'object' && 'Cycle' in tracking.prediction
			? tracking.prediction.Cycle
			: null
	);

	const insights = $derived(tracking?.insights ?? null);

	const decimalFmt = $derived(
		new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 })
	);

	const cards = $derived.by(() => {
		const out: string[] = [];
		if (insights?.cycle_length) {
			const s = insights.cycle_length;
			out.push(
				t(
					'insights.cycleAvg',
					{ count: s.count, mean: decimalFmt.format(s.mean), min: s.min, max: s.max },
					locale
				)
			);
		}
		if (insights?.period_length) {
			const p = insights.period_length;
			out.push(
				t('insights.periodAvg', { count: p.count, mean: decimalFmt.format(p.mean) }, locale)
			);
		}
		if (insights && insights.regularity !== null) {
			out.push(t('insights.regularity', { pct: insights.regularity }, locale));
		}
		if (forecast) {
			out.push(t('insights.luteal', { days: forecast.luteal_length }, locale));
		}
		return out;
	});
</script>

<section class="insights">
	<header>
		<button class="icon-btn" aria-label="Doctor PDF" title="Doctor PDF" disabled={pdfBusy} onclick={exportPdf}><FileDown size={22}/></button>
		<h1>{t('insights.statistics')}</h1>
		<button class="icon-btn" aria-label={t('fertility.settings')} onclick={onOpenSettings}><Settings2 size={22}/></button>
	</header>
	{#if pdfBusy}<p class="muted" role="status">Creating PDF…</p>{/if}
	{#if pdfErr}
		<p class="error" role="alert">{pdfErr}</p>
	{:else if pdfStatus}
		<p class="muted" role="status">{pdfStatus}</p>
	{/if}

	{#if !tracking}
		<p class="muted" role="status">{t('home.loading', undefined, locale)}</p>
	{:else}
		{#if mode === 'pregnancy'}
			<article class="clinician" role="note">
				<p>{t('pregnancy.pausedNote', undefined, locale)}</p>
			</article>
		{:else if mode === 'perimenopause'}
			<article class="insight-card" role="note">
				<p>{t('mode.perimenopauseNote', undefined, locale)}</p>
			</article>
		{/if}

		{#if forecast?.see_clinician}
			<article class="clinician" role="note">
				<p>{t('insights.clinician', undefined, locale)}</p>
			</article>
		{/if}

		<StatRings stats={tracking.insights} {locale} />
		<svg class="wave" viewBox="0 0 288 10" aria-hidden="true">
			<path d="M0 5 q6 -7 12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 t12 0 " fill="none" stroke="var(--line)" stroke-width="3"/>
		</svg>
		<FlowMatrix cycles={tracking.cycles} logs={tracking.logs} today={tracking.today} {locale} />
		{#if cards.length > 0}
			<details>
				<summary>{t('insights.details')}</summary>
				<p>{t('insights.explain')}</p>
			<ul class="cards">
				{#each cards as text (text)}
					<li class="insight-card">{text}</li>
				{/each}
			</ul>
			</details>
		{:else}
			<p class="muted">{t('insights.emptyCards', undefined, locale)}</p>
		{/if}

		{#if mode === 'ttc' || (mode !== 'perimenopause' && tracking.bbt.length > 0) || mode === 'period'}
			<BbtChart readings={tracking.bbt} shift={tracking.bbt_shift} {unit} {locale} />
		{/if}

		<CycleLengthChart
			history={tracking.insights.history}
			mean={tracking.insights.cycle_length?.mean ?? null}
			{locale}
		/>

		<FlowAndSymptomCharts
			logs={tracking.logs}
			symptomByPhase={tracking.symptom_by_phase}
			{locale}
		/>

		<CycleHistoryList
			cycles={tracking.cycles}
			outliers={forecast?.outliers ?? []}
			{locale}
		/>
	{/if}
</section>

<style>
	.insights { display: flex; flex-direction: column; gap: 24px; }
	header { display: grid; grid-template-columns: auto 1fr auto; align-items: center; margin-inline: -8px; }
	h1 { text-align: center; font-size: clamp(1.42rem, 6.9vw, 1.86rem); }
	.wave { width: 85%; margin: 6px auto; }
	details, .clinician { padding: 6px 16px; border-radius: 18px; background: var(--surface); }
	summary { padding-block: 11px; cursor: pointer; font-weight: 600; }
	details p, .cards { color: var(--muted); font-size: .94rem; }
	.cards { padding-inline-start: 20px; }
	.clinician { padding: 16px; background: var(--blush); }
</style>
