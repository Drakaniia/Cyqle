<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import type { Insights } from '#entities/tracking/types.ts';
	let { stats, locale = 'en' }: { stats: Insights; locale?: string } = $props();

	const numberFmt = $derived(new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }));

	const metrics = $derived([
		{ label: t('insights.length'), days: stats.cycle_length?.mean, color: 'var(--violet)' },
		{ label: t('insights.variation'), days: stats.cycle_length && stats.cycle_length.count > 1
			? stats.cycle_length.max - stats.cycle_length.min : undefined, color: 'var(--mint)' },
		{ label: t('insights.periodLength'), days: stats.period_length?.mean, color: 'var(--rose)' }
	]);
</script>

<div class="metrics">
	{#each metrics as item, index (item.label)}
		<div class="metric">
			<div class="ring">
				<svg viewBox="0 0 100 100" aria-hidden="true">
					<circle cx="50" cy="50" r="43" stroke="var(--surface)"/>
					{#if item.days !== undefined}
						<circle class="value" pathLength="35" cx="50" cy="50" r="43" stroke={item.color}
							transform="rotate(-90 50 50)" stroke-linecap="round"
							style:animation-delay="{index * 65}ms" stroke-dasharray="{Math.min(item.days,35)} 35"/>
					{/if}
				</svg>
				<span><b>{item.days === undefined ? '–' : numberFmt.format(Number(item.days.toFixed(1)))}</b>days</span>
			</div>
			{item.label}
		</div>
	{/each}
</div>

<style>
	.metrics { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 14px; }
	.metric { display: grid; align-content: start; justify-items: center; text-align: center; text-wrap: balance; gap: 10px; font-weight: 560; font-size: .94rem; line-height: 1.18; }
	.ring { width: 100%; max-width: 116px; position: relative; container-type: inline-size; }
	svg { width: 100%; display: block; fill: none; stroke-width: 11; }
	span { position: absolute; inset: 0; display: flex; flex-direction: column; justify-content: center; font-size: .82rem; color: var(--muted); font-weight: 450; }
	b { font-size: 25cqi; font-weight: 700; color: var(--text); line-height: 1; }
	.value { animation: draw 680ms var(--ease-out) backwards; }
	@keyframes draw { from { stroke-dasharray: 0 35; } }
</style>
