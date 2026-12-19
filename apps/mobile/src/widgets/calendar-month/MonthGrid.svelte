<script lang="ts">
	import { formatMonthYear, monthGrid, addDays } from '#shared/lib/dates.ts';
	import { t } from '#shared/i18n/index.ts';
	import type { Tracking } from '#entities/tracking/types.ts';

	let { year, month, locale, today, selected, tracking, onSelect }: {
		year: number; month: number; locale: string; today: string;
		selected: string; tracking: Tracking | null; onSelect: (day: string) => void;
	} = $props();

	const cells = $derived(monthGrid(year, month).filter(c => c.inMonth));
	const monthGridOffset = $derived((new Date(year, month, 1).getDay() + 6) % 7);
	const logs = $derived(new Set(tracking?.logs.map(log => log.date)));
	const prediction = $derived(tracking?.prediction);
	const projections = $derived(typeof prediction === 'object' && 'Cycle' in prediction ? prediction.Cycle.next : []);
	const showFertile = $derived(tracking?.current_mode !== 'perimenopause');

	function band(date: string) {
		if (tracking?.cycles.some(c => c.start <= date && date <= (c.end ?? today))) return 'period';
		if (projections.some(p => date >= p.range[0] && date <= p.range[1])) return 'predicted';
		if (showFertile && projections.some(p => date >= p.fertile[0] && date <= p.fertile[1])) return 'fertile';
		return null;
	}
</script>

<section>
	<h2>{formatMonthYear(year, month, locale)}</h2>
	<div class="grid">
		{#each cells as cell (cell.iso)}
			{@const date = cell.iso}
			{@const type = band(date)}
			{@const column = (monthGridOffset + cell.day - 1) % 7}
			{@const ovu = showFertile && projections.some(p => p.precise && p.ovulation === date)}
			{@const logged = logs.has(date)}
			<button style:grid-column={column + 1} aria-current={today === date ? 'date' : undefined}
				aria-pressed={selected === date} onclick={() => onSelect(date)}
				aria-label={[date, type && t(`calendar.legend.${type}`), ovu && t('calendar.day.ovulation'), logged && t('calendar.legend.logged')].filter(Boolean).join(', ')}>
				<span class="band {type ?? ''}"
					class:start={column === 0 || cell.day === 1 || type !== band(addDays(date,-1))}
					class:end={column === 6 || cell.day === cells.length || type !== band(addDays(date,1))}></span>
				<span class="num">{cell.day}</span>
				<span class="marks">{#if ovu}◇{/if}{#if logged}•{/if}</span>
			</button>
		{/each}
	</div>
</section>

<style>
	h2 { margin-block: 4px 10px; text-align: center; font-size: 1.05rem; font-weight: 620; color: var(--muted); }
	.grid { display: grid; grid-template-columns: repeat(7, minmax(0,1fr)); }
	button { position: relative; display: grid; place-items: center; min-height: clamp(44px, 12vw, 56px); font-weight: 580; }
	.band { position: absolute; inset-inline: 0; height: 32px; }
	.period { background: var(--rose); }
	.fertile { background: var(--sky); }
	.predicted { background: var(--blush); border-block: 1px dashed var(--accent); }
	.start { border-start-start-radius: 20px; border-end-start-radius: 20px; margin-inline-start: 2px; }
	.end { border-start-end-radius: 20px; border-end-end-radius: 20px; margin-inline-end: 2px; }
	.num { position: relative; min-width: 32px; height: 32px; border-radius: 50%; display: grid; place-items: center; }
	.period + .num, .fertile + .num { color: #211d2b; }
	button[aria-current] .num { color: #211d2b; font-weight: 720; background: var(--butter); }
	button[aria-pressed=true] .num { outline: 2px solid var(--text); outline-offset: 1px; animation: pop 360ms var(--spring); }
	.marks { position: absolute; inset-block-start: calc(50% + 16px); font-size: 12px; line-height: 1; font-weight: 800; }
</style>
