<script lang="ts">
	import ChartNoAxesColumn from '@lucide/svelte/icons/chart-no-axes-column';
	import type { Forecast } from '#entities/tracking/types.ts';
	import { addDays, diffDays } from '#shared/lib/dates.ts';
	import { t } from '#shared/i18n/index.ts';
	import Bloom from '#shared/ui/Bloom.svelte';

	let { forecast, today, locale, showFertile, onInsights, onCalendar }: {
		forecast: Forecast | null;
		today: string;
		locale: string;
		showFertile: boolean;
		onInsights: () => void;
		onCalendar: () => void;
	} = $props();

	const next = $derived(forecast?.next[0]);
	const day = $derived(forecast?.cycle_day ?? 1);
	const start = $derived(addDays(today, 1 - day));
	const count = $derived(Math.min(90, Math.max(1, day, Math.round(forecast?.mean_length ?? 28))));
	const fertile = $derived(showFertile && next ? next.fertile : null);
	const untilOvu = $derived(next?.precise && showFertile ? diffDays(today, next.ovulation) : -1);
	const min = $derived(next ? Math.max(0, diffDays(today, next.range[0])) : 0);
	const max = $derived(next ? Math.max(min, diffDays(today, next.range[1])) : 0);
	const late = $derived(forecast?.late_by ?? 0);
	const duration = $derived(late || (untilOvu >= 0 ? untilOvu : max));
	const label = $derived(late ? t('home.dial.late') : untilOvu >= 0
		? t(duration ? 'home.dial.ovulationIn' : 'home.dial.ovulation')
		: t(duration ? 'home.dial.periodIn' : 'home.dial.period'));
	const isRange = $derived(!late && untilOvu < 0 && min !== max);
	const remaining = $derived(isRange
		? t('home.dial.range', { min, max }, locale)
		: t('home.dial.duration', { days: duration }, locale));

	function point(index: number, radius = 134) {
		const angle = 2 * Math.PI * index / count;
		return { x: 160 + radius * Math.sin(angle), y: 160 - radius * Math.cos(angle) };
	}
	function arc(first: number, last: number) {
		const a = point(first);
		const b = point(last);
		return `M ${a.x} ${a.y} A 134 134 0 ${last - first > count / 2 ? 1 : 0} 1 ${b.x} ${b.y}`;
	}
	const marker = $derived(point(Math.min(count, day) - 1));
	const blueStart = $derived(fertile ? Math.max(0, diffDays(start, fertile[0])) : 0);
	const blueEnd = $derived(fertile ? Math.min(count - 1, diffDays(start, fertile[1])) : -1);
</script>

<div class="dial">
	<svg viewBox="0 0 320 320" class="wheel" aria-hidden="true">
		<g fill="none" stroke-width="24" stroke-linecap="round">
			<circle cx="160" cy="160" r="134" stroke="var(--line)" />
			{#if forecast}
				<path d={arc(0, Math.min(count - 1, Math.max(.01, forecast.period_length - 1)))} stroke="var(--rose)"/>
				{#if blueEnd >= blueStart}
					<path d={arc(blueStart, blueEnd + .01)} stroke="var(--sky)" />
				{/if}
			{/if}
		</g>
		{#each Array(count).keys() as i (i)}
			{@const dot = point(i, 111)}
			<circle cx={dot.x} cy={dot.y} r={i === day - 1 && forecast ? 3 : 1.65}
				fill={forecast && i < forecast.period_length ? 'var(--rose)' : i >= blueStart && i <= blueEnd ? 'var(--sky)' : 'var(--line)'}/>
		{/each}
		{#if forecast}
			{#if fertile && next?.precise && diffDays(start, next.ovulation) >= 0 && diffDays(start, next.ovulation) < count}
				{@const ovulation = point(diffDays(start, next.ovulation))}
				<circle cx={ovulation.x} cy={ovulation.y} r="12" fill="var(--sky)" stroke="var(--bg)" stroke-width="3" />
				<circle cx={ovulation.x} cy={ovulation.y} r="4" fill="#fff"/>
			{/if}
			<g class="marker">
				<circle cx={marker.x} cy={marker.y} r="19" fill="var(--bg)" stroke="var(--line)" stroke-width="1" />
				<text x={marker.x} y={marker.y + 6} fill="var(--text)" font-size="17" font-weight="700" text-anchor="middle">{day}</text>
			</g>
		{/if}
	</svg>
	<div class="readout">
		{#if forecast}
			<span class="cycle">{t('home.cycleDay', { day }, locale)}</span>
			{#if next || late}
				<span>{label}</span>
				<strong class:wide={isRange}>{remaining}</strong>
			{/if}
			<button onclick={onInsights}><ChartNoAxesColumn size={15}/> {t('home.statistics')}</button>
		{:else}
			<Bloom size={54} />
			<strong class="empty">{t('home.dial.empty')}</strong>
			<span>{t('home.dial.prompt')}</span>
			<button onclick={onCalendar}>{t('home.choose')}</button>
		{/if}
	</div>
</div>

<style>
	.dial { position: relative; width: min(100%, 43dvh, 372px); min-width: min(100%, 282px); margin: 0 auto; container-type: inline-size; }
	.wheel { width: 100%; display: block; overflow: visible; }
	.marker { filter: drop-shadow(0 3px 5px #39304b30); }
	.readout { position: absolute; inset: 17%; display: flex; align-items: center; justify-content: center; flex-direction: column; text-align: center; font-size: clamp(.87rem, 4.6cqi, 1.05rem); line-height: 1.25; }
	.cycle { color: var(--accent); font-size: .88em; font-weight: 620; margin-bottom: 3cqi; }
	strong { font-size: 12.5cqi; font-weight: 760; letter-spacing: -.055em; line-height: 1.12; }
	strong.wide { font-size: 9.5cqi; }
	strong.empty { font-size: 8cqi; margin: 4px 0; }
	button { position: relative; display: flex; align-items: center; gap: 5px; font-size: .88em; font-weight: 580; background: var(--surface); padding: 7px 14px; border-radius: 24px; margin-top: 3.4cqi; }
	button::after { content: ''; position: absolute; inset: -6px 0; }
	@keyframes turn { from { transform: rotate(-18deg) scale(.84); opacity: .35; } }
	.wheel { animation: turn 680ms var(--spring); }
	.readout { padding-inline: 3%; }
</style>
