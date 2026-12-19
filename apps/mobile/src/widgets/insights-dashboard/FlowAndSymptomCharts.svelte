<script lang="ts">
	import { symptomLabel, t, type MessageKey } from '#shared/i18n/index.ts';
	import type { DayLog, Flow, SymptomPhaseCount } from '#entities/tracking/types.ts';

	let {
		logs,
		symptomByPhase,
		locale = 'en'
	}: {
		logs: DayLog[];
		symptomByPhase: SymptomPhaseCount[];
		locale?: string;
	} = $props();

	const flowOrder: { value: Flow; key: MessageKey }[] = [
		{ value: 'spotting', key: 'log.flow.spotting' },
		{ value: 'light', key: 'log.flow.light' },
		{ value: 'medium', key: 'log.flow.medium' },
		{ value: 'heavy', key: 'log.flow.heavy' }
	];

	const flowStats = $derived.by(() => {
		const counts: Record<Flow, number> = { spotting: 0, light: 0, medium: 0, heavy: 0 };
		let total = 0;
		for (const l of logs) {
			if (l.flow) {
				counts[l.flow] += 1;
				total += 1;
			}
		}
		return { counts, total };
	});

	const topSymptoms = $derived(symptomByPhase.slice(0, 6));
</script>

<article class="card">
	<h2>{t('insights.flowTitle', undefined, locale)}</h2>
	{#if flowStats.total === 0}
		<p class="muted">{t('insights.flowEmpty', undefined, locale)}</p>
	{:else}
		<div class="bars">
			{#each flowOrder as f (f.value)}
				{@const count = flowStats.counts[f.value]}
				{@const pct = Math.round((count / flowStats.total) * 100)}
				<div class="bar-row">
					<div class="bar-head">
						<span>{t(f.key, undefined, locale)}</span>
						<span class="muted">{count} ({pct}%)</span>
					</div>
					<div class="track" aria-hidden="true">
						<div class="fill" style={`width: ${pct}%`}></div>
					</div>
				</div>
			{/each}
		</div>
	{/if}
</article>

<article class="card">
	<h2>{t('insights.symptomsTitle', undefined, locale)}</h2>
	{#if topSymptoms.length === 0}
		<p class="muted">{t('insights.symptomsEmpty', undefined, locale)}</p>
	{:else}
		<ul class="sym-list">
			{#each topSymptoms as item (item.key)}
				<li class="sym-row">
					<div class="sym-head">
						<span class="sym-name">{symptomLabel(item.key, locale)}</span>
						<span class="muted">{item.total}</span>
					</div>
					<div class="phase-grid">
						<span>M: {item.menstrual}</span>
						<span>F: {item.follicular}</span>
						<span>O: {item.ovulatory}</span>
						<span>L: {item.luteal}</span>
					</div>
				</li>
			{/each}
		</ul>
		<p class="muted legend">M: Menstrual, F: Follicular, O: Ovulatory, L: Luteal</p>
	{/if}
</article>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding-top: 24px;
		border-top: 1px solid var(--line);
	}
	h2 {
		margin: 0;
		font-size: 1.28rem;
		margin-bottom: 6px;
	}
	p {
		margin: 0;
	}
	.bars {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.bar-row {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.bar-head {
		display: flex;
		justify-content: space-between;
		font-size: 0.9rem;
		font-weight: 600;
	}
	.track {
		height: 8px;
		border-radius: 999px;
		background: var(--surface);
		overflow: hidden;
	}
	.fill {
		height: 100%;
		border-radius: 999px;
		background: var(--rose);
	}
	.sym-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.sym-row {
		padding: 10px 12px;
		border-radius: 12px;
		background: var(--surface);
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.sym-head {
		display: flex;
		justify-content: space-between;
		font-weight: 600;
		font-size: 0.92rem;
	}
	.phase-grid {
		display: grid;
		grid-template-columns: repeat(4, 1fr);
		gap: 6px;
		font-size: 0.82rem;
		color: var(--muted);
	}
	.legend {
		font-size: 0.8rem;
	}
</style>
