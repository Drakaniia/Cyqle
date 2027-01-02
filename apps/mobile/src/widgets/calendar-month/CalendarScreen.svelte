<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import { t } from '#shared/i18n/index.ts';
	import {
		addDays,
		formatIso,
		formatShortDate,
		parseIso,
		weekdayShortLabels
	} from '#shared/lib/dates.ts';
	import Sheet from '#shared/ui/Sheet.svelte';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import PeriodDates from '#features/period-dates/PeriodDates.svelte';
	import MonthGrid from './MonthGrid.svelte';
	import type { Cycle } from '#entities/tracking/types.ts';

	const INITIAL_PAST = 6;
	const INITIAL_FUTURE = 6;
	const LOAD_BATCH = 6;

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

	const monthIndex = (iso: string) => {
		const d = parseIso(iso);
		return d.getFullYear() * 12 + d.getMonth();
	};

	let startIdx = $state(0);
	let endIdx = $state(0);
	let toolbar: HTMLElement;
	let root = $state<HTMLElement>();
	let topSentinel = $state<HTMLElement>();
	let bottomSentinel = $state<HTMLElement>();
	let selected = $state<string | null>(null);
	let busy = $state(false);
	let editing = $state<Cycle | null>(null);
	let confirmDeleteId = $state<string | null>(null);
	let initialized = false;
	let loadingEdge = false;
	let lastTarget: { date: string } | null = null;

	const months = $derived(
		Array.from({ length: Math.max(0, endIdx - startIdx + 1) }, (_, i) => startIdx + i)
	);

	function scrollContainer(): HTMLElement | null {
		return root?.closest<HTMLElement>('.panel') ?? null;
	}

	async function scrollToMonth(idx: number, behavior: 'auto' | 'smooth' | 'instant' = 'auto') {
		await tick();
		const el = root?.querySelector<HTMLElement>(`[data-month="${idx}"]`);
		const panel = scrollContainer();
		if (!panel || !el) return;
		const pinned = getComputedStyle(toolbar).position === 'sticky';
		const inset = pinned ? toolbar.offsetHeight + parseFloat(getComputedStyle(panel).paddingTop) : 0;
		const offset = el.getBoundingClientRect().top - panel.getBoundingClientRect().top - inset;
		panel.scrollBy({ top: offset - 8, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : behavior });
	}

	function ensureRange(center: number) {
		if (!initialized || center < startIdx || center > endIdx) {
			startIdx = center - INITIAL_PAST;
			endIdx = center + INITIAL_FUTURE;
			initialized = true;
			return true;
		}
		return false;
	}

	$effect(() => {
		if (!active) {
			selected = null;
			confirmDeleteId = null;
			return;
		}
		if (target !== lastTarget) {
			lastTarget = target;
			const anchorIso = target?.date ?? todayIso;
			const center = monthIndex(anchorIso);
			ensureRange(center);
			const targetDate = target?.date;
			selected =
				targetDate && targetDate !== todayIso && untrack(() => canOpenDate(targetDate))
					? targetDate
					: null;
			confirmDeleteId = null;
			void scrollToMonth(center, 'auto');
		} else if (!initialized) {
			const center = monthIndex(todayIso);
			ensureRange(center);
			void scrollToMonth(center, 'auto');
		}
	});

	onMount(() => {
		const container = scrollContainer();
		const observer = new IntersectionObserver(
			async (entries) => {
				if (loadingEdge || !entries.some((e) => e.isIntersecting)) return;
				loadingEdge = true;
				try {
					const hitTop = entries.some((e) => e.target === topSentinel && e.isIntersecting);
					const hitBottom = entries.some((e) => e.target === bottomSentinel && e.isIntersecting);
					if (hitTop && container) {
						const prevHeight = container.scrollHeight;
						const prevTop = container.scrollTop;
						startIdx -= LOAD_BATCH;
						await tick();
						container.scrollTop = prevTop + (container.scrollHeight - prevHeight);
					} else if (hitBottom) {
						endIdx += LOAD_BATCH;
						await tick();
					}
				} finally {
					loadingEdge = false;
				}
			},
			{ root: container, rootMargin: '400px 0px' }
		);
		if (topSentinel) observer.observe(topSentinel);
		if (bottomSentinel) observer.observe(bottomSentinel);
		return () => observer.disconnect();
	});

	export function hasDetail(): boolean {
		return selected !== null;
	}

	export function closeDetail(): boolean {
		if (selected === null) return false;
		editing = null;
		selected = null;
		confirmDeleteId = null;
		return true;
	}

	function jumpToToday() {
		const idx = monthIndex(todayIso);
		ensureRange(idx);
		selected = null;
		confirmDeleteId = null;
		void scrollToMonth(idx, 'smooth');
	}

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

	function canOpenDate(iso: string): boolean {
		return iso <= todayIso || isPredicted(iso) || isFertile(iso) || isOvulation(iso);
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

	async function removeDay(c: Cycle, iso: string) {
		if (trackingStore.offline) return;
		const effectiveEnd = c.end ?? todayIso;
		if (iso === c.start && c.start === effectiveEnd) {
			await removeCycle(c);
			return;
		}
		busy = true;
		let ok = false;
		if (iso === c.start) {
			ok = await trackingStore.endPeriod(c.id, c.version, c.end ?? null, addDays(c.start, 1));
		} else if (iso === effectiveEnd) {
			ok = await trackingStore.endPeriod(c.id, c.version, addDays(effectiveEnd, -1));
		}
		if (ok) closeDetail();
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

<section class="calendar" bind:this={root}>
	<div class="toolbar" bind:this={toolbar}>
		<header>
			<h1>{t('calendar.title')}</h1>
			<button type="button" class="link today-btn" onclick={jumpToToday}>{t('common.today')}</button>
		</header>
		<div class="legend">
			<span class="period">{t('calendar.legend.period')}</span>
			<span class="predicted">{t('calendar.legend.predicted')}</span>
			{#if tracking?.current_mode !== 'perimenopause'}<span class="fertile">{t('calendar.legend.fertile')}</span>{/if}
			{#if tracking?.current_mode !== 'perimenopause'}<span class="glyph">◇ {t('calendar.legend.ovulation')}</span>{/if}
			<span class="glyph">• {t('calendar.legend.logged')}</span>
		</div>
		<div class="weekdays" aria-hidden="true">
			{#each weekdays as wd, i (i)}<span>{wd}</span>{/each}
		</div>
	</div>
	<div class="sentinel" bind:this={topSentinel} aria-hidden="true"></div>
	<div class="months">
		{#each months as idx (idx)}
			<div class="month-slot" data-month={idx}>
				<MonthGrid
					year={Math.floor(idx / 12)}
					month={idx % 12}
					{locale}
					today={todayIso}
					selected={selected ?? ''}
					{tracking}
					onSelect={(date) => {
						selected = selected === date || !canOpenDate(date) ? null : date;
						confirmDeleteId = null;
					}}
				/>
			</div>
		{/each}
	</div>
	<div class="sentinel" bind:this={bottomSentinel} aria-hidden="true"></div>
</section>

{#if active && selected}
	<Sheet title={formatShortDate(selectedIso, locale)} onClose={closeDetail}>
		<div class="detail-meta">
			{#if selectedCycle}{t('calendar.day.period')}
			{:else if isPredicted(selectedIso)}{t('calendar.day.predicted')}
			{:else if isOvulation(selectedIso)}{t('calendar.day.ovulation')}
			{:else if isFertile(selectedIso)}{t('calendar.day.fertile')}{/if}
		</div>
		{#if isFertile(selectedIso)}<p class="muted">{t('fertility.disclaimer')}</p>{/if}
		{#if trackingStore.error}<p class="error" role="alert">{trackingStore.error}</p>{/if}
		<div class="actions">
			{#if selectedIso <= todayIso}
				<button type="button" class="btn primary" onclick={() => onOpenLog(selectedIso)}>
					{t('calendar.day.openLog', { date: formatShortDate(selectedIso, locale) }, locale)}
				</button>
				{#if canEndOngoingHere}
					<button type="button" class="btn" disabled={busy || trackingStore.offline} onclick={endHere}>
						{t('calendar.day.endPeriod')}
					</button>
				{:else if !selectedCycle}
					<button type="button" class="btn" disabled={busy || trackingStore.offline} onclick={startHere}>
						{t('calendar.day.startPeriod')}
					</button>
				{/if}
				{#if selectedCycle}
					{@const cycle = selectedCycle}
					{@const effectiveEnd = cycle.end ?? todayIso}
					{@const isMultiDay = effectiveEnd > cycle.start}
					{@const isStart = selectedIso === cycle.start}
					{@const isEnd = selectedIso === effectiveEnd}
					{#if editing}
						{@const original = editing}
						<PeriodDates initial={original} today={todayIso} {locale} {busy} onCancel={() => editing = null}
							onSave={async (start, end) => {
								busy = true;
								if (await trackingStore.endPeriod(original.id, original.version, end, start)) closeDetail();
								busy = false;
							}}/>
					{:else}
						{#if isMultiDay && (isStart || isEnd)}
							<button
								type="button"
								class="btn"
								disabled={busy || trackingStore.offline}
								onclick={() => removeDay(cycle, selectedIso)}
							>
								{t('calendar.day.removeDay', undefined, locale)}
							</button>
						{/if}
						<button type="button" class="btn" disabled={busy || trackingStore.offline} onclick={() => editing = cycle}>
							{t('calendar.day.editPeriod', undefined, locale)}
						</button>
					{/if}
					<button
						type="button"
						class="btn danger"
						disabled={busy || trackingStore.offline}
						onclick={() => (confirmDeleteId === cycle.id ? removeCycle(cycle) : (confirmDeleteId = cycle.id))}
					>
						{confirmDeleteId === cycle.id
							? t('calendar.day.confirmDelete', { start: formatShortDate(cycle.start, locale) }, locale)
							: t('calendar.day.deletePeriod')}
					</button>
					{#if !editing && isMultiDay && !isStart && !isEnd}
						<p class="muted middle-hint">{t('calendar.day.middleDayHint', undefined, locale)}</p>
					{/if}
				{/if}
			{:else}
				<p class="muted">{t('calendar.future')}</p>
			{/if}
		</div>
	</Sheet>
{/if}

<style>
	.calendar, .months { display: grid; gap: 14px; }
	.toolbar {
		display: grid; gap: 9px; position: sticky; top: env(safe-area-inset-top, 0px); z-index: 2;
		background: var(--bg); box-shadow: 0 -36px var(--bg);
	}
	.months { gap: 26px; }
	.month-slot { scroll-margin-top: calc(env(safe-area-inset-top, 0px) + 52px); }
	.sentinel { height: 1px; }
	header, .legend, .actions { display: flex; align-items: center; gap: 10px; }
	header { justify-content: space-between; }
	h1 { font-size: 2.15rem; }
	.today-btn { min-height: 44px; padding-inline: 20px; background: var(--blush); border-radius: 30px; }
	.legend { flex-wrap: wrap; color: var(--muted); font-size: .8rem; gap: 3px 10px; justify-content: center; }
	.legend span:not(.glyph)::before { display: inline-block; content: ''; height: 10px; width: 10px; border-radius: 50%; margin-inline-end: 5px; }
	.period::before { background: var(--rose); }
	.predicted::before { background: var(--blush); border: 1px dashed var(--accent); }
	.fertile::before { background: var(--sky); }
	.weekdays { display: grid; grid-template-columns: repeat(7, 1fr); text-align: center; font-weight: 610; font-size: .8rem; padding-block: 8px; color: var(--muted); border-bottom: 1px solid var(--line); }
	@media (max-height: 510px) { .toolbar { position: static; } }
	.detail-meta { font-weight: 600; color: var(--muted); font-size: .95rem; }
	p { font-size: .87rem; }
	.actions { flex-wrap: wrap; gap: 8px; }
	.middle-hint { flex: 1 0 100%; }
	.btn { min-height: 44px; flex: 1 auto; padding: 9px 12px; font-size: .91rem; }
</style>
