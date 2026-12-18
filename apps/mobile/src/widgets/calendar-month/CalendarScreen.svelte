<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import {
		formatMonthYear,
		formatShortDate,
		monthGrid,
		parseIso,
		weekdayShortLabels
	} from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Cycle } from '#entities/tracking/types.ts';

	let {
		locale = 'en',
		onOpenLog
	}: {
		locale?: string;
		onOpenLog: (date: string) => void;
	} = $props();

	const tracking = $derived(trackingStore.data);
	const todayIso = $derived(tracking?.today ?? new Date().toISOString().slice(0, 10));

	const initial = $derived(parseIso(todayIso));
	let year = $state(new Date().getFullYear());
	let month = $state(new Date().getMonth());
	let initializedMonth = $state(false);
	let selected = $state<string | null>(null);
	let busy = $state(false);
	let confirmDeleteId = $state<string | null>(null);

	$effect(() => {
		if (!initializedMonth && tracking?.today) {
			year = initial.getFullYear();
			month = initial.getMonth();
			selected = tracking.today;
			initializedMonth = true;
		}
	});

	const weekdays = $derived(weekdayShortLabels(locale));
	const cells = $derived(monthGrid(year, month));
	const forecast = $derived(
		tracking?.prediction && typeof tracking.prediction === 'object' && 'Cycle' in tracking.prediction
			? tracking.prediction.Cycle
			: null
	);

	const logSet = $derived(new Set((tracking?.logs ?? []).map((l) => l.date)));

	function findCycle(iso: string): Cycle | null {
		for (const c of tracking?.cycles ?? []) {
			const end = c.end ?? c.start;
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
		return forecast.next.some((p) => iso >= p.fertile[0] && iso <= p.fertile[1]);
	}

	function isOvulation(iso: string): boolean {
		if (!forecast) return false;
		return forecast.next.some((p) => p.precise && p.ovulation === iso);
	}

	function stepMonth(delta: number) {
		const d = new Date(year, month + delta, 1);
		year = d.getFullYear();
		month = d.getMonth();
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

<section class="calendar">
	<header class="cal-head">
		<button
			type="button"
			class="nav-btn"
			aria-label={t('calendar.prevMonth', undefined, locale)}
			onclick={() => stepMonth(-1)}
		>
			‹
		</button>
		<h1>{formatMonthYear(year, month, locale)}</h1>
		<button
			type="button"
			class="nav-btn"
			aria-label={t('calendar.nextMonth', undefined, locale)}
			onclick={() => stepMonth(1)}
		>
			›
		</button>
	</header>

	<div class="weekdays" aria-hidden="true">
		{#each weekdays as wd, i (i)}
			<span>{wd}</span>
		{/each}
	</div>

	<div class="grid" role="grid" aria-label={formatMonthYear(year, month, locale)}>
		{#each cells as cell (cell.iso)}
			{@const period = findCycle(cell.iso) !== null}
			{@const predicted = !period && isPredicted(cell.iso)}
			{@const fertile = !period && isFertile(cell.iso)}
			{@const ovulation = !period && isOvulation(cell.iso)}
			{@const hasLog = logSet.has(cell.iso)}
			{@const isToday = cell.iso === todayIso}
			{@const isSelected = cell.iso === selectedIso}
			<button
				type="button"
				class="cell"
				class:out={!cell.inMonth}
				class:period
				class:predicted
				class:fertile
				class:today={isToday}
				class:selected={isSelected}
				aria-label={cell.iso}
				aria-pressed={isSelected}
				onclick={() => {
					selected = cell.iso;
					confirmDeleteId = null;
				}}
			>
				<span class="num">{cell.day}</span>
				{#if ovulation}
					<span class="ovu" aria-hidden="true">◇</span>
				{/if}
				{#if hasLog}
					<span class="log-dot" aria-hidden="true"></span>
				{/if}
			</button>
		{/each}
	</div>

	<ul class="legend">
		<li><span class="swatch period" aria-hidden="true"></span>{t('calendar.legend.period', undefined, locale)}</li>
		<li><span class="swatch predicted" aria-hidden="true"></span>{t('calendar.legend.predicted', undefined, locale)}</li>
		<li><span class="swatch fertile" aria-hidden="true"></span>{t('calendar.legend.fertile', undefined, locale)}</li>
		<li><span class="swatch ovu-mark" aria-hidden="true">◇</span>{t('calendar.legend.ovulation', undefined, locale)}</li>
		<li><span class="swatch dot-mark" aria-hidden="true"></span>{t('calendar.legend.logged', undefined, locale)}</li>
	</ul>

	<article class="detail">
		<div class="detail-head">
			<strong>{formatShortDate(selectedIso, locale)}</strong>
			<div class="badges">
				{#if selectedCycle}
					<span class="badge">{t('calendar.day.period', undefined, locale)}</span>
				{:else if isPredicted(selectedIso)}
					<span class="badge">{t('calendar.day.predicted', undefined, locale)}</span>
				{/if}
				{#if isFertile(selectedIso)}
					<span class="badge">{t('calendar.day.fertile', undefined, locale)}</span>
				{/if}
				{#if isOvulation(selectedIso)}
					<span class="badge">{t('calendar.day.ovulation', undefined, locale)}</span>
				{/if}
			</div>
		</div>

		{#if trackingStore.error}
			<p class="error" role="alert">{trackingStore.error}</p>
		{/if}

		<div class="detail-actions">
			<button type="button" class="btn primary" onclick={() => onOpenLog(selectedIso)}>
				{t('calendar.day.openLog', { date: formatShortDate(selectedIso, locale) }, locale)}
			</button>

			{#if selectedCycle}
				{#if confirmDeleteId === selectedCycle.id}
					<button
						type="button"
						class="btn danger"
						disabled={busy || trackingStore.offline}
						onclick={() => removeCycle(selectedCycle)}
					>
						{t('calendar.day.confirmDelete', { start: formatShortDate(selectedCycle.start, locale) }, locale)}
					</button>
				{:else}
					<button
						type="button"
						class="btn"
						disabled={busy || trackingStore.offline}
						onclick={() => (confirmDeleteId = selectedCycle.id)}
					>
						{t('calendar.day.deletePeriod', undefined, locale)}
					</button>
				{/if}
			{:else if canEndOngoingHere}
				<button
					type="button"
					class="btn"
					disabled={busy || trackingStore.offline}
					onclick={endHere}
				>
					{t('calendar.day.endPeriod', undefined, locale)}
				</button>
			{:else if selectedIso <= todayIso}
				<button
					type="button"
					class="btn"
					disabled={busy || trackingStore.offline}
					onclick={startHere}
				>
					{t('calendar.day.startPeriod', undefined, locale)}
				</button>
			{/if}
		</div>
	</article>
</section>

<style>
	.calendar {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.cal-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.cal-head h1 {
		font-size: 1.35rem;
		text-align: center;
	}
	.nav-btn {
		min-width: 44px;
		min-height: 44px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 30%, transparent);
		background: var(--surface);
		color: var(--text);
		font-size: 1.35rem;
		line-height: 1;
	}
	.weekdays,
	.grid {
		display: grid;
		grid-template-columns: repeat(7, minmax(0, 1fr));
		gap: 4px;
	}
	.weekdays span {
		text-align: center;
		font-size: 0.8rem;
		font-weight: 600;
		color: var(--muted);
		padding: 4px 0;
	}
	.cell {
		position: relative;
		min-height: 44px;
		border-radius: 10px;
		border: 2px solid transparent;
		background: var(--surface);
		color: var(--text);
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		padding: 4px 0;
		font-weight: 600;
		transition: transform 110ms var(--ease-out);
	}
	.cell:active {
		transform: scale(0.95);
	}
	.cell.out {
		opacity: 0.42;
	}
	.cell.period {
		background: var(--accent);
		color: var(--accent-text);
	}
	.cell.predicted {
		border-style: dashed;
		border-color: var(--accent);
	}
	.cell.fertile {
		border-style: dotted;
		border-color: var(--text);
	}
	.cell.today {
		box-shadow: inset 0 0 0 2px var(--text);
	}
	.cell.period.today {
		box-shadow: inset 0 0 0 2px var(--accent-text);
	}
	.cell.selected {
		outline: 2px solid var(--accent);
		outline-offset: 1px;
	}
	.ovu {
		position: absolute;
		top: 2px;
		right: 4px;
		font-size: 0.65rem;
		line-height: 1;
	}
	.log-dot {
		position: absolute;
		bottom: 4px;
		width: 5px;
		height: 5px;
		border-radius: 999px;
		background: currentColor;
	}
	.legend {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-wrap: wrap;
		gap: 10px 14px;
		font-size: 0.82rem;
		color: var(--muted);
	}
	.legend li {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.swatch {
		width: 14px;
		height: 14px;
		border-radius: 4px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.swatch.period {
		background: var(--accent);
	}
	.swatch.predicted {
		border: 2px dashed var(--accent);
	}
	.swatch.fertile {
		border: 2px dotted var(--text);
	}
	.swatch.ovu-mark {
		font-size: 0.85rem;
		color: var(--text);
	}
	.swatch.dot-mark {
		width: 6px;
		height: 6px;
		border-radius: 999px;
		background: var(--text);
	}
	.detail {
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 16px;
		border-radius: var(--radius);
		background: var(--surface);
	}
	.detail-head {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 8px;
	}
	.badges {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
	}
	.badge {
		padding: 2px 8px;
		border-radius: 999px;
		background: var(--bg);
		font-size: 0.8rem;
		font-weight: 600;
	}
	.detail-actions {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.btn.danger {
		background: var(--danger);
		color: var(--bg);
	}
	@media (prefers-reduced-motion: reduce) {
		.cell:active {
			transform: none;
		}
	}
</style>
