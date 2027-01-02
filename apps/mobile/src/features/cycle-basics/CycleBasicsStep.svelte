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
		<button class="icon-btn" aria-label="One day less" disabled={(length ?? 28) <= 18} onclick={() => length = (length ?? 28) - 1}><Minus/></button>
		<div class="ruler">
			<input aria-label={t('onboarding.cycle.typicalLength')} aria-valuetext={length ? `${length} days` : 'Not set'}
				type="range" min="18" max="60" step="1" value={length ?? 28}
				oninput={(event) => length = Number(event.currentTarget.value)} />
			<div class="numbers" aria-hidden="true"><span>18</span><span>39</span><span>60</span></div>
		</div>
		<button class="icon-btn" aria-label="One day more" disabled={(length ?? 28) >= 60} onclick={() => length = (length ?? 28) + 1}><Plus/></button>
	</div>
	<p class="muted">{t('onboarding.lengthSkip')}</p>
{/if}

<style>
	.month, .length { display: flex; justify-content: space-between; align-items: center; }
	.month { margin-top: 4px; }
	.icon-btn { background: var(--surface); }
	.dates { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 4px 0; text-align: center; }
	.dates span { color: var(--muted); font-size: .82rem; }
	.dates button { width: min(100%, 44px); margin: auto; height: 44px; border-radius: 50%; font-weight: 580; }
	.dates button.today { background: var(--butter); color: #211d2b; }
	.dates button[aria-pressed=true] { background: var(--accent); color: var(--accent-text); animation: pop 320ms var(--spring); }
	.length { gap: 10px; margin-block: 12px; }
	.ruler { flex: 1; position: relative; }
	.numbers { position: absolute; inset: 100% 6px auto; display: flex; justify-content: space-between; color: var(--muted); font-size: .8rem; }
	.ruler input[type=range] {
		display: block; cursor: grab; appearance: none; width: 100%; padding: 0; margin: 0;
		border: none; touch-action: none; background: transparent;
	}
	.ruler input:active { cursor: grabbing; }
	input::-webkit-slider-runnable-track {
		height: 21px;
		background: repeating-linear-gradient(to right, var(--muted) 0 1px, transparent 1px calc(100% / 42));
	}
	input::-webkit-slider-thumb {
		appearance: none; width: 16px; height: 38px; margin-top: -9px; border-radius: 12px;
		background: var(--accent); box-shadow: 0 0 0 3px var(--bg);
	}
	@media (max-height: 740px) { .dates button { height: 40px; } }
</style>
