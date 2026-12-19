<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { addDays, parseIso } from '#shared/lib/dates.ts';
	let { today, locale, onCalendar }: { today: string; locale: string; onCalendar: (date: string) => void } = $props();
	const dates = $derived(Array.from({ length: 7 }, (_, i) => addDays(today, i - 3)));
</script>

<div class="week">
	{#each dates as date (date)}
		{@const d = parseIso(date)}
		<button aria-label={d.toLocaleDateString(locale, {dateStyle:'full'})} aria-current={date === today ? 'date' : undefined} onclick={() => onCalendar(date)}>
			<span>{d.getDate()}</span>
			{date === today ? t('common.today') : d.toLocaleDateString(locale, { weekday: 'short' })}
		</button>
	{/each}
</div>

<style>
	.week { display: grid; grid-template-columns: repeat(7,minmax(0,1fr)); margin-inline: -5px; }
	button { font-size: .75rem; display: grid; justify-items: center; gap: 5px; color: var(--muted); }
	span { background: var(--surface); display: grid; place-items: center; width: min(91%, 44px); aspect-ratio: 1; font-weight: 630; font-size: 1rem; border-radius: 50%; color: var(--text); }
	button[aria-current] { font-weight: 650; color: var(--text); }
	button[aria-current] span { background: var(--butter); color: #211d2b; }
</style>
