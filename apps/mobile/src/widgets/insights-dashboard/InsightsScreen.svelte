<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Me } from '#entities/tracking/types.ts';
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

	const forecast = $derived(
		tracking?.prediction && typeof tracking.prediction === 'object' && 'Cycle' in tracking.prediction
			? tracking.prediction.Cycle
			: null
	);

	const insights = $derived(tracking?.insights ?? null);

	const cards = $derived.by(() => {
		const out: string[] = [];
		if (insights?.cycle_length) {
			const s = insights.cycle_length;
			out.push(
				t(
					'insights.cycleAvg',
					{ count: s.count, mean: s.mean.toFixed(1), min: s.min, max: s.max },
					locale
				)
			);
		}
		if (insights?.period_length) {
			const p = insights.period_length;
			out.push(
				t('insights.periodAvg', { count: p.count, mean: p.mean.toFixed(1) }, locale)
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
	<header class="top">
		<h1>{t('insights.title', undefined, locale)}</h1>
		<button type="button" class="settings-btn" onclick={onOpenSettings}>
			{t('fertility.settings', undefined, locale)}
		</button>
	</header>

	{#if !tracking}
		<p class="muted" role="status">{t('home.loading', undefined, locale)}</p>
	{:else}
		{#if forecast?.see_clinician}
			<article class="clinician" role="note">
				<p>{t('insights.clinician', undefined, locale)}</p>
			</article>
		{/if}

		{#if cards.length > 0}
			<ul class="cards">
				{#each cards as text (text)}
					<li class="insight-card">{text}</li>
				{/each}
			</ul>
		{:else}
			<p class="muted">{t('insights.emptyCards', undefined, locale)}</p>
		{/if}

		<BbtChart readings={tracking.bbt} shift={tracking.bbt_shift} {unit} {locale} />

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
	.insights {
		display: flex;
		flex-direction: column;
		gap: 16px;
	}
	.top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.settings-btn {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--surface);
		color: var(--text);
		font-weight: 600;
		font-size: 0.88rem;
	}
	.clinician {
		padding: 14px 16px;
		border-radius: var(--radius);
		background: var(--surface);
		border: 1.5px solid var(--accent);
	}
	.clinician p {
		margin: 0;
		font-size: 0.92rem;
	}
	.cards {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.insight-card {
		padding: 14px 16px;
		border-radius: var(--radius);
		background: var(--surface);
		font-size: 0.95rem;
		font-weight: 500;
	}
</style>
