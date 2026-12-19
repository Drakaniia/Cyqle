<script lang="ts">
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import { formatIso, formatMonthYear, monthGrid, parseIso, weekdayShortLabels } from '#shared/lib/dates.ts';
	import { t } from '#shared/i18n/index.ts';

	let {
		question, lastStart = $bindable(), length = $bindable()
	}: {
		question: 'date' | 'length';
		lastStart: string | null;
		length: number | undefined;
	} = $props();

	const today = formatIso(new Date());
	let shown = $state(new Date());
	const year = $derived(shown.getFullYear());
	const month = $derived(shown.getMonth());

	function shift(delta: number) {
		shown = new Date(year, month + delta, 1);
	}

	$effect(() => {
		if (lastStart) shown = parseIso(lastStart);
	});
</script>

{#if question === 'date'}
	<h1>{t('onboarding.cycle.lastStart')}</h1>
	<p class="muted">{t('onboarding.firstDay')}</p>
	<div class="month">
		<button class="icon-btn" aria-label={t('calendar.prevMonth')} onclick={() => shift(-1)}><ChevronLeft /></button>
		<strong aria-live="polite">{formatMonthYear(year, month)}</strong>
		<button class="icon-btn" aria-label={t('calendar.nextMonth')} disabled={formatIso(new Date(year, month + 1, 1)) > today} onclick={() => shift(1)}><ChevronRight /></button>
	</div>
	<div class="dates">
		{#each weekdayShortLabels() as label, i (i)}<span>{label}</span>{/each}
		{#each monthGrid(year, month).filter(c => c.inMonth) as day (day.iso)}
			<button style:grid-column={(parseIso(day.iso).getDay() + 6) % 7 + 1}
				disabled={day.iso > today} aria-label={day.iso} aria-pressed={lastStart === day.iso}
				class:today={day.iso === today} onclick={() => lastStart = day.iso}>{day.day}</button>
		{/each}
	</div>
{:else}
	<h1>{t('onboarding.length')}</h1>
	<p class="muted">{t('onboarding.lengthHelp')}</p>
	<div class="length">
		<button class="icon-btn" aria-label="One day less" disabled={(length ?? 28) <= 18} onclick={() => length = Math.min(60, Math.floor(length ?? 28) - 1)}><Minus/></button>
		<label><input aria-label={t('onboarding.cycle.typicalLength')} type="number" inputmode="numeric" min="18" max="60" placeholder="–" bind:value={length} />days</label>
		<button class="icon-btn" aria-label="One day more" disabled={(length ?? 28) >= 60} onclick={() => length = Math.max(18, Math.floor(length ?? 28) + 1)}><Plus/></button>
	</div>
	{#if length !== undefined && (!Number.isInteger(length) || length < 18 || length > 60)}
		<p class="error" role="alert">Enter a whole number between 18 and 60.</p>
	{:else}
		<p class="muted">{t('onboarding.lengthSkip')}</p>
	{/if}
{/if}

<style>
	.month, .length { display: flex; justify-content: space-between; align-items: center; }
	.month { margin-top: 14px; }
	.icon-btn { background: var(--surface); }
	.dates { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 4px 0; text-align: center; }
	.dates span { color: var(--muted); font-size: .82rem; }
	.dates button { width: min(100%, 44px); margin: auto; height: 44px; border-radius: 50%; font-weight: 580; }
	.dates button.today { background: var(--butter); color: #211d2b; }
	.dates button[aria-pressed=true] { background: var(--text); color: var(--bg); animation: pop 320ms var(--spring); }
	.length { margin-block: clamp(12px, 4dvh, 48px); gap: 12px; }
	.length label { display: grid; place-content: center; text-align: center; border-radius: 50%; background: var(--blush); aspect-ratio: 1; max-width: 208px; min-width: 0; }
	.length input { background: transparent; border: 0; padding: 0; text-align: center; font-size: 4.25rem; font-weight: 700; line-height: 1; appearance: textfield; }
	input::-webkit-inner-spin-button { appearance: none; }
</style>
