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
			{date === today ? t('common.today') : d.toLocaleDateString(locale, { weekday: 'short' })}
			<span>{d.getDate()}</span>
		</button>
	{/each}
</div>

<style>
	.week { display: grid; grid-template-columns: repeat(7,minmax(0,1fr)); margin-inline: -4px; padding-block: 6px; border-block: 1px solid var(--line); }
	button { font-size: .75rem; display: grid; justify-items: center; gap: 5px; color: var(--muted); }
	span { display: grid; place-items: center; width: min(94%, 36px); aspect-ratio: 1; font-weight: 630; font-size: 1rem; border-radius: 50%; color: var(--text); }
	button[aria-current] { font-weight: 650; color: var(--text); }
	button[aria-current] span { background: var(--accent); color: var(--accent-text); }
</style>
