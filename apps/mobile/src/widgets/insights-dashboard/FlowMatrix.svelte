<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { addDays, diffDays, formatShortDate } from '#shared/lib/dates.ts';
	import type { Cycle, DayLog } from '#entities/tracking/types.ts';

	let { cycles, logs, today, locale }: {
		cycles: Cycle[]; logs: DayLog[]; today: string; locale: string;
	} = $props();

	const order = ['spotting', 'light', 'medium', 'heavy'] as const;
	const flow = $derived(new Map(logs.filter(l => l.flow).map(l => [l.date, l.flow])));
	const rows = $derived(cycles.slice().sort((a,b) => b.start.localeCompare(a.start))
		.map(c => ({
			start: c.start,
			days: Array.from({length: Math.max(0, Math.min(10, diffDays(c.start, c.end ?? today) + 1))},
				(_,i) => flow.get(addDays(c.start, i)))
		})).filter(row => row.days.some(Boolean)).slice(0, 6));
	const columns = $derived(Array.from({length: Math.max(7,...rows.map(row => row.days.length))}, (_, i) => i));
</script>

{#if rows.length}
	<section>
		<h2>{t('insights.periodFlow')}</h2>
		<div class="legend">
			{#each order as intensity (intensity)}
				<span><i class={intensity}></i>{t(`log.flow.${intensity}`, undefined, locale)}</span>
			{/each}
		</div>
		<table>
			<caption class="sr-only">Logged flow by day of each period</caption>
			<thead>
				<tr><th scope="col">Day</th>{#each columns as i (i)}<th scope="col">{i + 1}</th>{/each}</tr>
			</thead>
			<tbody>
				{#each rows as row (row.start)}
					<tr>
						<th scope="row">{formatShortDate(row.start,locale)}</th>
						{#each columns as i (i)}
							{@const entry = row.days[i]}
							<td>
								{#if entry}
									<div class={entry} title={t(`log.flow.${entry}`, undefined, locale)}>
										<span class="sr-only">{t(`log.flow.${entry}`, undefined, locale)}</span>
										{#each Array(order.indexOf(entry) + 1).keys() as j (j)}<b></b>{/each}
									</div>
								{:else}<span class="sr-only">No flow logged</span>{/if}
							</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		</table>
		{#if columns.length === 10}<small class="muted">First 10 days of each period</small>{/if}
	</section>
{/if}

<style>
	h2 { text-align: center; }
	.legend, .legend span, td div { display: flex; justify-content: center; align-items: center; }
	.legend { flex-wrap: wrap; gap: 12px; margin-block: 20px 10px; font-size: .81rem; }
	.legend span { gap: 5px; }
	i { width: 12px; height: 12px; border-radius: 50%; }
	table { width: 100%; table-layout: fixed; border-spacing: 3px 9px; font-size: .82rem; }
	th { font-weight: 550; }
	th:first-child { width: 19%; text-align: start; }
	thead { color: var(--muted); }
	td { padding: 0; }
	td div { height: 21px; border-radius: 4px; gap: 2px; }
	b { height: 5px; width: 2px; background: currentColor; border-radius: 2px; }
	.spotting { background: #ffd0e0; color: #842248; }
	.light { background: #ff91b7; color: #79204c; }
	.medium { background: #e44884; color: white; }
	.heavy { background: #902258; color: white; }
</style>
