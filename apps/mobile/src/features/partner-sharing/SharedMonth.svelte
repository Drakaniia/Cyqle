<script lang="ts">
	import { untrack } from 'svelte';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { formatMonthYear, monthGrid, parseIso, weekdayShortLabels } from '#shared/lib/dates.ts';
	import { t } from '#shared/i18n/index.ts';
	import type { PartnerSummary } from '#entities/tracking/types.ts';

	let { summary, locale = 'en' }: { summary: PartnerSummary; locale?: string } = $props();
	let month = $state(untrack(() => parseIso(summary.as_of)));
	const year = $derived(month.getFullYear());
	const index = $derived(month.getMonth());
	const range = $derived(summary.next_period?.range);
	const fertile = $derived(summary.fertile_window);
</script>

<section class="month" aria-label={t('partner.month.aria', undefined, locale)}>
	<header>
		<button
			type="button"
			class="icon-btn"
			aria-label={t('partner.month.prev', undefined, locale)}
			onclick={() => (month = new Date(year, index - 1, 1))}
		>
			<ChevronLeft aria-hidden="true" />
		</button>
		<h3 aria-live="polite">{formatMonthYear(year, index, locale)}</h3>
		<button
			type="button"
			class="icon-btn"
			aria-label={t('partner.month.next', undefined, locale)}
			onclick={() => (month = new Date(year, index + 1, 1))}
		>
			<ChevronRight aria-hidden="true" />
		</button>
	</header>
	<div class="grid">
		{#each weekdayShortLabels(locale) as day, i (i)}
			<small class="muted wd">{day}</small>
		{/each}
		{#each monthGrid(year, index) as cell (cell.iso)}
			{@const iso = cell.iso}
			{@const logged = summary.periods?.some((p) => p.start <= iso && iso <= (p.end ?? p.start))}
			{@const expected = Boolean(range && range[0] <= iso && iso <= range[1])}
			{@const possible = Boolean(fertile && fertile.start <= iso && iso <= fertile.end)}
			{#if cell.inMonth}
				<span
					class="day"
					class:logged
					class:expected
					class:possible
					class:today={iso === summary.as_of}
				>
					{cell.day}
					<span class="sr-only">
						{logged
							? t('partner.month.period', undefined, locale)
							: expected
								? t('partner.month.predictedDay', undefined, locale)
								: possible
									? t('partner.month.fertileDay', undefined, locale)
									: ''}
					</span>
				</span>
			{:else if cell.day > 14}
				<span></span>
			{/if}
		{/each}
	</div>
	<footer>
		{#if summary.periods}
			<small class="logged">{t('partner.month.period', undefined, locale)}</small>
		{/if}
		{#if range}
			<small class="expected">{t('partner.month.predicted', undefined, locale)}</small>
		{/if}
		{#if fertile}
			<small class="possible">{t('partner.month.fertile', undefined, locale)}</small>
		{/if}
	</footer>
</section>

<style>
	.month {
		padding: 14px;
		border-radius: var(--radius);
		background: var(--surface);
		display: grid;
		gap: 12px;
	}
	header, footer { display: flex; align-items: center; justify-content: space-between; }
	.icon-btn { transition: transform 120ms var(--ease-out), background-color 140ms var(--ease-out); }
	.icon-btn:active { transform: scale(0.95); }
	.grid { display: grid; grid-template-columns: repeat(7, 1fr); gap: 4px; text-align: center; }
	.wd { font-weight: 600; padding-bottom: 4px; }
	.day { line-height: 2.25; font-variant-numeric: tabular-nums; border-radius: 10px; }
	footer { justify-content: center; gap: 8px; flex-wrap: wrap; }
	footer small { padding: 4px 10px; border-radius: 8px; font-weight: 560; }
	.possible { background: var(--ice); }
	.expected { border: 1px dashed var(--accent); }
	.logged { background: var(--blush); }
	.today { font-weight: 760; text-decoration: underline; text-underline-offset: 4px; }
</style>
