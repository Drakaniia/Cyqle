<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { formatShortDate } from '#shared/lib/dates.ts';
	import { displayTemp, formatTemp } from '#shared/lib/temperature.ts';
	import type { BbtLog, BbtShift, Temperature } from '#entities/tracking/types.ts';

	let {
		readings,
		shift,
		unit,
		locale = 'en'
	}: {
		readings: BbtLog[];
		shift: BbtShift | null;
		unit: Temperature;
		locale?: string;
	} = $props();

	const W = 340;
	const H = 176;
	const PAD = { top: 18, right: 16, bottom: 28, left: 46 };

	// Plot the most recent 30 readings so labels stay legible on narrow screens.
	const recent = $derived(readings.slice(-30));

	const chart = $derived.by(() => {
		if (recent.length < 2) return null;
		const vals = recent.map((r) => displayTemp(r.celsius, unit));
		const coverDisp = shift ? displayTemp(shift.cover_line, unit) : null;
		const all = coverDisp !== null ? [...vals, coverDisp] : vals;
		const rawMin = Math.min(...all);
		const rawMax = Math.max(...all);
		const pad = Math.max(unit === 'f' ? 0.3 : 0.15, (rawMax - rawMin) * 0.2);
		const minY = rawMin - pad;
		const maxY = rawMax + pad;
		const spanY = maxY - minY || 1;

		const plotW = W - PAD.left - PAD.right;
		const plotH = H - PAD.top - PAD.bottom;

		const xOf = (i: number) =>
			PAD.left + (recent.length === 1 ? plotW / 2 : (i / (recent.length - 1)) * plotW);
		const yOf = (v: number) => PAD.top + plotH - ((v - minY) / spanY) * plotH;

		const points = recent.map((r, i) => ({
			date: r.date,
			celsius: r.celsius,
			disturbed: r.disturbed,
			x: xOf(i),
			y: yOf(vals[i])
		}));

		// Connect only undisturbed readings in sequence.
		const polyline = points
			.filter((p) => !p.disturbed)
			.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`)
			.join(' ');

		const coverY = coverDisp !== null ? yOf(coverDisp) : null;
		const shiftPoint = shift ? points.find((p) => p.date === shift.ovulation) ?? null : null;
		const midY = (minY + maxY) / 2;

		return {
			points,
			polyline,
			coverY,
			shiftPoint,
			ticks: [
				{ val: maxY, y: yOf(maxY) },
				{ val: midY, y: yOf(midY) },
				{ val: minY, y: yOf(minY) }
			],
			firstDate: recent[0].date,
			lastDate: recent[recent.length - 1].date
		};
	});
</script>

<article class="card">
	<h2>{t('insights.bbtTitle', undefined, locale)}</h2>

	{#if !chart}
		<p class="muted">{t('insights.bbtEmpty', undefined, locale)}</p>
	{:else}
		{#if shift}
			<p class="status">
				{t(
					'insights.bbtShift',
					{
						date: formatShortDate(shift.ovulation, locale),
						cover: formatTemp(shift.cover_line, unit, locale)
					},
					locale
				)}
			</p>
		{:else}
			<p class="muted status">{t('insights.bbtNoShift', undefined, locale)}</p>
		{/if}

		<svg
			class="svg"
			viewBox={`0 0 ${W} ${H}`}
			role="img"
			aria-label={t('insights.bbtTitle', undefined, locale)}
		>
			{#each chart.ticks as tick (tick.val)}
				<line
					x1={PAD.left}
					x2={W - PAD.right}
					y1={tick.y}
					y2={tick.y}
					stroke="currentColor"
					stroke-opacity="0.14"
					stroke-width="1"
				/>
				<text
					x={PAD.left - 6}
					y={tick.y + 4}
					text-anchor="end"
					font-size="10"
					fill="var(--muted)"
				>
					{tick.val.toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 })}°
				</text>
			{/each}

			{#if chart.coverY !== null}
				<line
					x1={PAD.left}
					x2={W - PAD.right}
					y1={chart.coverY}
					y2={chart.coverY}
					stroke="var(--accent)"
					stroke-width="1.5"
					stroke-dasharray="5 4"
				/>
			{/if}

			{#if chart.shiftPoint}
				<line
					x1={chart.shiftPoint.x}
					x2={chart.shiftPoint.x}
					y1={PAD.top}
					y2={H - PAD.bottom}
					stroke="var(--accent)"
					stroke-opacity="0.5"
					stroke-width="1.5"
				/>
			{/if}

			{#if chart.polyline}
				<polyline
					points={chart.polyline}
					fill="none"
					stroke="var(--text)"
					stroke-width="2"
					stroke-linejoin="round"
					stroke-linecap="round"
				/>
			{/if}

			{#each chart.points as p (p.date)}
				{#if p.disturbed}
					<circle
						cx={p.x}
						cy={p.y}
						r="4"
						fill="var(--surface)"
						stroke="var(--muted)"
						stroke-width="2"
					/>
				{:else}
					<circle
						cx={p.x}
						cy={p.y}
						r={chart.shiftPoint?.date === p.date ? 5 : 3.5}
						fill={chart.shiftPoint?.date === p.date ? 'var(--accent)' : 'var(--text)'}
					/>
				{/if}
			{/each}

			<text x={PAD.left} y={H - 6} font-size="10" fill="var(--muted)">
				{formatShortDate(chart.firstDate, locale)}
			</text>
			<text x={W - PAD.right} y={H - 6} text-anchor="end" font-size="10" fill="var(--muted)">
				{formatShortDate(chart.lastDate, locale)}
			</text>
		</svg>

		<p class="muted legend">{t('insights.bbtDisturbedLegend', undefined, locale)}</p>
	{/if}
</article>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding-top: 24px;
		border-top: 1px solid var(--line);
	}
	h2 {
		margin: 0;
		font-size: 1.28rem;
		margin-bottom: 6px;
	}
	.status {
		margin: 0;
		font-size: 0.9rem;
		font-weight: 500;
	}
	.svg {
		width: 100%;
		height: auto;
		display: block;
	}
	.legend {
		margin: 0;
		font-size: 0.82rem;
	}
</style>
