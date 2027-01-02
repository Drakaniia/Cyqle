<script module lang="ts">
	// A fresh WebView gets one entrance, even if Home is remounted later.
	let hasOpened = false;
</script>

<script lang="ts">
	import { onMount } from 'svelte';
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

	const maskId = $props.id();
	let dial: HTMLDivElement;
	let opening = $state(!hasOpened);

	onMount(() => {
		hasOpened = true;
		if (!opening) return;
		// Drop the mask and stagger styles so synced data appears immediately.
		const intro = dial.getAnimations({ subtree: true });
		void Promise.allSettled(intro.map(animation => animation.finished)).then(() => {
			opening = false;
		});
	});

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
	const ovulationDay = $derived(fertile && next?.precise ? diffDays(start, next.ovulation) : -1);
</script>

<div class="dial" bind:this={dial} class:opening>
	<div class="petals" class:empty={!forecast}>
		<Bloom size={320} detailed spread={forecast ? .77 : 1} turn={360 * (day - 1) / count}/>
	</div>
	{#if forecast}
		<svg viewBox="0 0 320 320" class="wheel" aria-hidden="true">
			{#if opening}
				<mask id={maskId}>
					<circle class="sweep" cx="160" cy="160" r="134" transform="rotate(-90 160 160)"
						fill="none" stroke="white" stroke-width="18" stroke-linecap="round" pathLength="1" />
				</mask>
			{/if}
			<g mask={opening ? `url(#${maskId})` : undefined} fill="none" stroke-width="14" stroke-linecap="round">
				<circle cx="160" cy="160" r="134" stroke="var(--paper)" />
				<path d={arc(0, Math.min(count - 1, Math.max(.01, forecast.period_length - 1)))} stroke="var(--rose)"/>
				{#if blueEnd >= blueStart}
					<path d={arc(blueStart, blueEnd + .01)} stroke="var(--sky)" />
				{/if}
			</g>
			{#each Array(count).keys() as i (i)}
				{@const dot = point(i, 118)}
				<circle class="dot" style:--position={i / count} cx={dot.x} cy={dot.y} r={i === day - 1 ? 3 : 1.65}
					fill={i < forecast.period_length ? 'var(--rose)' : i >= blueStart && i <= blueEnd ? 'var(--sky)' : 'var(--muted)'}/>
			{/each}
			{#if ovulationDay >= 0 && ovulationDay < count}
				{@const ovulation = point(ovulationDay)}
				<g class="ovulation" style:--position={ovulationDay / count}>
					<circle cx={ovulation.x} cy={ovulation.y} r="12" fill="var(--sky)" stroke="var(--bg)" stroke-width="3" />
					<circle cx={ovulation.x} cy={ovulation.y} r="4" fill="#fff"/>
				</g>
			{/if}
			{#if opening}
				<circle class="pulse" cx={marker.x} cy={marker.y} r="19" fill="none" stroke="var(--accent)" stroke-width="2" opacity="0" />
			{/if}
			<g class="marker">
				<circle cx={marker.x} cy={marker.y} r="19" fill="var(--bg)" stroke="var(--line)" stroke-width="1" />
				<text x={marker.x} y={marker.y + 6} fill="var(--text)" font-size="17" font-weight="700" text-anchor="middle">{day}</text>
			</g>
		</svg>
	{/if}
	<div class="readout">
		{#if forecast}
			<span class="cycle">{t('home.cycleDay', { day }, locale)}</span>
			{#if next || late}
				<span>{label}</span>
				<strong class:wide={isRange}>{remaining}</strong>
			{/if}
			<button onclick={onInsights}><ChartNoAxesColumn size={15}/> {t('home.statistics')}</button>
		{:else}
			<strong class="empty">{t('home.dial.empty')}</strong>
			<span>{t('home.dial.prompt')}</span>
			<button onclick={onCalendar}>{t('home.choose')}</button>
		{/if}
	</div>
</div>

<style>
	.dial { position: relative; aspect-ratio: 1; width: min(100%, 41dvh, 360px); min-width: min(100%, 282px); margin: 0 auto; container-type: inline-size; }
	.petals { position: absolute; inset: 4%; opacity: .4; }
	.petals.empty { inset: -1%; opacity: 1; }
	.petals :global(svg) { width: 100%; height: auto; }
	.opening .petals { animation: bloom 720ms var(--ease-out); }
	.wheel { position: relative; width: 100%; display: block; overflow: visible; }
	.marker { filter: drop-shadow(0 3px 5px #39304b30); }
	.readout { position: absolute; inset: 18%; background: var(--bg); border-radius: 50%; box-shadow: 0 3px 18px #68163817; display: flex; align-items: center; justify-content: center; flex-direction: column; text-align: center; font-size: clamp(.87rem, 4.6cqi, 1.05rem); line-height: 1.25; }
	.cycle { color: var(--accent); font-size: .88em; font-weight: 620; margin-bottom: 3cqi; }
	strong { font-size: 12.5cqi; font-family: var(--display); font-weight: 510; letter-spacing: -.055em; line-height: 1.12; }
	strong.wide { font-size: 9.5cqi; }
	strong.empty { font-size: 8.2cqi; margin: 4px 0; }
	button { position: relative; display: flex; align-items: center; gap: 5px; font-size: .88em; font-weight: 580; background: var(--blush); color: var(--accent); padding: 8px 14px; border-radius: 24px; margin-top: 3.4cqi; }
	button::after { content: ''; position: absolute; inset: -6px 0; }
	.readout { padding-inline: 3%; }

	@media (prefers-reduced-motion: no-preference) {
		.opening { --sweep: 720ms; }
		.sweep {
			stroke-dasharray: 1 1;
			animation: draw var(--sweep) linear;
		}
		.opening .dot {
			transform-origin: center;
			animation: chase 240ms var(--ease-out) calc(var(--position) * var(--sweep) + 40ms) backwards;
		}
		.opening .ovulation, .opening .marker, .pulse {
			transform-box: fill-box;
			transform-origin: center;
		}
		.opening .ovulation { animation: land 240ms var(--spring) calc(var(--position) * var(--sweep)) backwards; }
		.opening .marker { animation: land 300ms var(--spring) var(--sweep) backwards; }
		.pulse { animation: ripple 300ms var(--ease-out) calc(var(--sweep) + 60ms); }

		.opening .readout > :global(*) { animation: rise 280ms var(--ease-out) 100ms backwards; }
		.opening .readout > :nth-child(2) { animation-delay: 200ms; }
		.opening .readout > :nth-child(3) { animation-delay: 280ms; }
		.opening .readout > button:last-child { animation-delay: 380ms; }
	}
	@keyframes draw { from { stroke-dashoffset: 1; } }
	@keyframes chase {
		from { opacity: 0; transform: rotate(-24deg) scale(.94); }
		30% { opacity: 1; }
	}
	@keyframes rise { from { opacity: 0; transform: translateY(8px); } }
	@keyframes land {
		from { opacity: 0; transform: scale(.9); }
		40% { opacity: 1; transform: scale(1.07); }
	}
	@keyframes ripple {
		from { opacity: .42; }
		to { opacity: 0; transform: scale(1.55); }
	}
</style>
