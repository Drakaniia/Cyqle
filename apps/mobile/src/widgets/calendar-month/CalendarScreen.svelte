<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import {
		formatIso,
		formatShortDate,
		parseIso,
		weekdayShortLabels
	} from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import MonthGrid from './MonthGrid.svelte';
	import type { Cycle } from '#entities/tracking/types.ts';

	let {
		locale = 'en',
		target,
		active,
		onOpenLog
	}: {
		locale?: string;
		target: { date: string } | null;
		active: boolean;
		onOpenLog: (date: string) => void;
	} = $props();

	const tracking = $derived(trackingStore.data);
	const todayIso = $derived(tracking?.today ?? formatIso(new Date()));

	let year = $state(new Date().getFullYear());
	let month = $state(new Date().getMonth());
	let calendar = $state<HTMLElement>();
	let travel = $state(0);
	let selected = $state<string | null>(null);
	let busy = $state(false);
	let confirmDeleteId = $state<string | null>(null);

	$effect(() => {
		if (!active) confirmDeleteId = null;
	});

	$effect(() => {
		const initial = parseIso(target?.date ?? todayIso);
		year = initial.getFullYear();
		month = initial.getMonth();
		selected = target && target.date !== todayIso ? target.date : null;
		confirmDeleteId = null;
		travel = 0;
	});

	const weekdays = $derived(weekdayShortLabels(locale));
	const forecast = $derived(
		tracking?.prediction && typeof tracking.prediction === 'object' && 'Cycle' in tracking.prediction
			? tracking.prediction.Cycle
			: null
	);


	function findCycle(iso: string): Cycle | null {
		for (const c of tracking?.cycles ?? []) {
			const end = c.end ?? todayIso;
			if (iso >= c.start && iso <= end) return c;
		}
		return null;
	}

	function isPredicted(iso: string): boolean {
		if (!forecast) return false;
		return forecast.next.some((p) => iso >= p.range[0] && iso <= p.range[1]);
	}

	function isFertile(iso: string): boolean {
		if (!forecast) return false;
		return tracking?.current_mode !== 'perimenopause' && forecast.next.some((p) => iso >= p.fertile[0] && iso <= p.fertile[1]);
	}

	function isOvulation(iso: string): boolean {
		if (!forecast) return false;
		return tracking?.current_mode !== 'perimenopause' && forecast.next.some((p) => p.precise && p.ovulation === iso);
	}

	function stepMonth(delta: number) {
		const d = new Date(year, month + delta, 1);
		travel = Math.sign(delta) * (document.documentElement.dir === 'rtl' ? -26 : 26);
		year = d.getFullYear();
		month = d.getMonth();
		selected = confirmDeleteId = null;
		calendar?.scrollIntoView({ block: 'start' });
	}

	const selectedIso = $derived(selected ?? todayIso);
	const selectedCycle = $derived(findCycle(selectedIso));
	const ongoingCycle = $derived((tracking?.cycles ?? []).find((c) => !c.end) ?? null);
	const canEndOngoingHere = $derived(
		Boolean(ongoingCycle && selectedIso >= ongoingCycle.start && selectedIso <= todayIso)
	);

	async function startHere() {
		if (trackingStore.offline) return;
		busy = true;
		await trackingStore.startPeriod(selectedIso);
		busy = false;
	}

	async function endHere() {
		if (!ongoingCycle || trackingStore.offline) return;
		busy = true;
		await trackingStore.endPeriod(ongoingCycle.id, ongoingCycle.version, selectedIso);
		busy = false;
	}

	async function removeCycle(c: Cycle) {
		if (trackingStore.offline) return;
		busy = true;
		await trackingStore.deletePeriod(c.id, c.version);
		confirmDeleteId = null;
		busy = false;
	}
</script>

<section class="calendar" bind:this={calendar}>
	<header>
		<button class="icon-btn" aria-label={t('calendar.prevMonth')} onclick={() => stepMonth(-1)}><ChevronLeft/></button>
		<h1>{t('calendar.title')}</h1>
		<button class="icon-btn" aria-label={t('calendar.nextMonth')} onclick={() => stepMonth(1)}><ChevronRight/></button>
	</header>
	<div class="legend">
		<span class="period">{t('calendar.legend.period')}</span>
		<span class="predicted">{t('calendar.legend.predicted')}</span>
		{#if tracking?.current_mode !== 'perimenopause'}<span class="fertile">{t('calendar.legend.fertile')}</span>{/if}
	</div>
	<div class="weekdays" aria-hidden="true">
		{#each weekdays as wd, i (i)}<span>{wd}</span>{/each}
	</div>
	{#key year * 12 + month}
		<div class="months" class:arrive={travel !== 0} style:--travel={`${travel}px`}>
			{#each [0,1] as offset (offset)}
				<MonthGrid {year} month={month + offset} {locale} today={todayIso} selected={selectedIso}
					{tracking} onSelect={date => { selected = selected === date ? null : date; confirmDeleteId = null; }} />
			{/each}
		</div>
	{/key}
	<div class="legend">
		{#if tracking?.current_mode !== 'perimenopause'}◇ {t('calendar.legend.ovulation')}{/if}
		• {t('calendar.legend.logged')}
		<button class="link" onclick={() => stepMonth((parseIso(todayIso).getFullYear() - year) * 12 + parseIso(todayIso).getMonth() - month)}>{t('common.today')}</button>
	</div>
	{#if selected}
		<article class="detail" aria-live="polite">
			<div class="detail-head">
				<strong>{formatShortDate(selectedIso, locale)}</strong>
				{#if selectedCycle}{t('calendar.day.period')}
				{:else if isPredicted(selectedIso)}{t('calendar.day.predicted')}
				{:else if isOvulation(selectedIso)}{t('calendar.day.ovulation')}
				{:else if isFertile(selectedIso)}{t('calendar.day.fertile')}{/if}
				<button class="link" onclick={() => selected = null}>{t('common.done')}</button>
			</div>
			{#if isFertile(selectedIso)}<p class="muted">{t('fertility.disclaimer')}</p>{/if}
			{#if trackingStore.error}<p class="error" role="alert">{trackingStore.error}</p>{/if}
			<div class="actions">
				{#if selectedIso <= todayIso}
					<button class="btn primary" onclick={() => onOpenLog(selectedIso)}>{t('calendar.day.openLog', {date: formatShortDate(selectedIso, locale)}, locale)}</button>
					{#if canEndOngoingHere}
						<button class="btn" disabled={busy || trackingStore.offline} onclick={endHere}>{t('calendar.day.endPeriod')}</button>
					{:else if !selectedCycle}
						<button class="btn" disabled={busy || trackingStore.offline} onclick={startHere}>{t('calendar.day.startPeriod')}</button>
					{/if}
					{#if selectedCycle}
						{@const cycle = selectedCycle}
						<button class="btn danger" disabled={busy || trackingStore.offline}
							onclick={() => confirmDeleteId === cycle.id ? removeCycle(cycle) : confirmDeleteId = cycle.id}>
							{confirmDeleteId === cycle.id ? t('calendar.day.confirmDelete', { start: formatShortDate(cycle.start, locale) }, locale) : t('calendar.day.deletePeriod')}
						</button>
					{/if}
				{:else}
					<p class="muted">{t('calendar.future')}</p>
				{/if}
			</div>
		</article>
	{/if}
</section>

<style>
	.calendar, .months { display: grid; gap: 16px; }
	.calendar { overflow: clip; overflow-clip-margin: 5px; }
	.months { gap: 25px; }
	header, .legend, .detail-head, .actions { display: flex; align-items: center; gap: 10px; }
	header { justify-content: space-between; }
	:global([dir=rtl]) header :global(svg) { transform: scaleX(-1); }
	h1 { font-size: 1.82rem; }
	.legend { justify-content: center; flex-wrap: wrap; color: var(--muted); font-size: .8rem; gap: 12px; }
	.legend span::before { display: inline-block; content: ''; height: 10px; width: 10px; border-radius: 50%; margin-inline-end: 5px; }
	.period::before { background: var(--rose); }
	.predicted::before { background: var(--blush); border: 1px dashed var(--accent); }
	.fertile::before { background: var(--sky); }
	.weekdays { display: grid; grid-template-columns: repeat(7, 1fr); text-align: center; font-weight: 610; font-size: .8rem; padding-block: 10px; background: var(--bg); position: sticky; top: env(safe-area-inset-top, 0px); z-index: 2; }
	.detail { position: sticky; bottom: var(--nav-height); background: var(--bg); padding: 8px 0 14px; border-top: 1px solid var(--line); z-index: 3; }
	.detail-head .link { margin-inline-start: auto; }
	p { font-size: .87rem; margin-bottom: 8px; }
	.actions { flex-wrap: wrap; gap: 6px; }
	.btn { min-height: 44px; flex: 1 auto; padding: 9px 12px; font-size: .91rem; }
</style>
