<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { formatShortDate } from '#shared/lib/dates.ts';
	import type { CycleRecord } from '#entities/tracking/types.ts';

	let {
		history,
		mean,
		locale = 'en'
	}: {
		history: CycleRecord[];
		mean: number | null;
		locale?: string;
	} = $props();

	const W = 340;
	const H = 160;
	const PAD = { top: 20, right: 12, bottom: 26, left: 32 };

	const recent = $derived(history.slice(-12));

	const chart = $derived.by(() => {
		if (recent.length === 0) return null;
		const maxLen = Math.max(35, ...recent.map((c) => c.length));
		const plotW = W - PAD.left - PAD.right;
		const plotH = H - PAD.top - PAD.bottom;
		const slot = plotW / recent.length;
		const barW = Math.min(26, Math.max(10, slot * 0.64));
		const yOf = (v: number) => PAD.top + plotH - (v / maxLen) * plotH;

		const bars = recent.map((c, i) => {
			const x = PAD.left + i * slot + (slot - barW) / 2;
			const y = yOf(c.length);
			return {
				...c,
				x,
				y,
				w: barW,
				h: Math.max(2, PAD.top + plotH - y),
				cx: x + barW / 2
			};
		});

		return {
			bars,
			meanY: mean !== null ? yOf(mean) : null,
			maxLen,
			baselineY: PAD.top + plotH
		};
	});
</script>

<article class="card">
	<h2>{t('insights.historyChartTitle', undefined, locale)}</h2>

	{#if !chart}
		<p class="muted">{t('insights.historyChartEmpty', undefined, locale)}</p>
	{:else}
		<svg
			class="svg"
			viewBox={`0 0 ${W} ${H}`}
			role="img"
			aria-label={t('insights.historyChartTitle', undefined, locale)}
		>
			<line
				x1={PAD.left}
				x2={W - PAD.right}
				y1={chart.baselineY}
				y2={chart.baselineY}
				stroke="currentColor"
				stroke-opacity="0.2"
				stroke-width="1"
			/>

			{#if chart.meanY !== null && mean !== null}
				<line
					x1={PAD.left}
					x2={W - PAD.right}
					y1={chart.meanY}
					y2={chart.meanY}
					stroke="var(--accent)"
					stroke-width="1.5"
					stroke-dasharray="4 3"
				/>
				<text x={PAD.left - 4} y={chart.meanY + 3} text-anchor="end" font-size="9" fill="var(--accent)">
					{Math.round(mean)}
				</text>
			{/if}

			{#each chart.bars as bar (bar.start)}
				{@const dimmed = bar.excluded || bar.outlier}
				<rect
					x={bar.x}
					y={bar.y}
					width={bar.w}
					height={bar.h}
					rx="4"
					fill={dimmed ? 'transparent' : 'var(--accent)'}
					stroke={dimmed ? 'var(--muted)' : 'none'}
					stroke-width={dimmed ? '1.5' : '0'}
					stroke-dasharray={bar.excluded ? '3 2' : 'none'}
				/>
				<text x={bar.cx} y={bar.y - 4} text-anchor="middle" font-size="9.5" fill="var(--text)">
					{bar.length}
				</text>
				<text x={bar.cx} y={H - 8} text-anchor="middle" font-size="8.5" fill="var(--muted)">
					{formatShortDate(bar.start, locale).split(' ')[0]}
				</text>
			{/each}
		</svg>
	{/if}
</article>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 16px 18px;
		border-radius: var(--radius);
		background: var(--surface);
	}
	h2 {
		margin: 0;
		font-size: 1.05rem;
	}
	.svg {
		width: 100%;
		height: auto;
		display: block;
	}
	p {
		margin: 0;
	}
</style>
