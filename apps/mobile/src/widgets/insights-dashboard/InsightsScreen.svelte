<script lang="ts">
	import { core, errorText } from '#shared/api/core.ts';
	import Bloom from '#shared/ui/Bloom.svelte';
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

	let patterns = $state(false);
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

		<div class="views" role="group" aria-label="Insight view">
			<button aria-pressed={!patterns} onclick={() => patterns = false}>Cycle history</button>
			<button aria-pressed={patterns} onclick={() => patterns = true}>Daily patterns</button>
		</div>
		{#key patterns}
			<div class="report">
				{#if patterns}
					<FlowMatrix cycles={tracking.cycles} logs={tracking.logs} today={tracking.today} {locale} />
					<FlowAndSymptomCharts
						logs={tracking.logs}
						symptomByPhase={tracking.symptom_by_phase}
						{locale}
					/>
					{#if mode === 'ttc' || (mode !== 'perimenopause' && tracking.bbt.length > 0) || mode === 'period'}
						<BbtChart readings={tracking.bbt} shift={tracking.bbt_shift} {unit} {locale} />
					{/if}
				{:else}
					{#if tracking.insights.cycle_length || tracking.insights.period_length}
						<StatRings stats={tracking.insights} {locale} />
					{:else}
						<div class="begin">
							<Bloom size={102} spread={tracking.cycles.length ? .87 : .58} detailed/>
							<p>{t('insights.emptyCards', undefined, locale)}</p>
						</div>
					{/if}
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
					{/if}
					<CycleLengthChart
						history={tracking.insights.history}
						mean={tracking.insights.cycle_length?.mean ?? null}
						{locale}
					/>
					<CycleHistoryList
						cycles={tracking.cycles}
						outliers={forecast?.outliers ?? []}
						{locale}
					/>
				{/if}
			</div>
		{/key}
	{/if}
</section>

<style>
	.insights { display: flex; flex-direction: column; gap: 24px; }
	header { display: grid; grid-template-columns: auto 1fr auto; align-items: center; margin-inline: -8px; }
	h1 { text-align: center; font-size: clamp(1.42rem, 6.9vw, 1.86rem); }
	.views { display: flex; border-bottom: 1px solid var(--line); }
	.views button { flex: 1; min-height: 46px; color: var(--muted); font-weight: 560; position: relative; }
	.views button[aria-pressed=true] { color: var(--accent); }
	.views button::after {
		content: ''; position: absolute; inset: auto 0 -1px; height: 3px; background: var(--accent);
		transform: scaleX(0); transition: transform 240ms var(--ease-out); border-radius: 4px;
	}
	.views button[aria-pressed=true]::after { transform: scaleX(1); }
	.report { display: grid; min-width: 0; grid-template-columns: minmax(0, 1fr); gap: 24px; animation: reveal 240ms var(--ease-out); }
	.begin { display: grid; justify-items: center; padding-block: 16px; gap: 16px; }
	.begin p { text-wrap: balance; text-align: center; max-width: 32ch; }
	@keyframes reveal { from { opacity: 0; transform: translateY(8px); } }
	details, .clinician { padding: 6px 16px; border-radius: 18px; background: var(--surface); }
	summary { padding-block: 11px; cursor: pointer; font-weight: 600; }
	details p, .cards { color: var(--muted); font-size: .94rem; }
	.cards { padding-inline-start: 20px; }
	.clinician { padding: 16px; background: var(--blush); }
</style>
