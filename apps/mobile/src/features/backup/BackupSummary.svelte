<script lang="ts">
	import type { BackupPreview } from '#shared/api/core.ts';

	let { preview, locale }: { preview: BackupPreview; locale: string } = $props();
	const rows = $derived([
		['Periods', preview.periods],
		['Daily logs', preview.daily_logs],
		['Temperatures', preview.temperatures],
		['Tests', preview.tests],
		['Life stages', preview.stages],
		['Pregnancies', preview.pregnancies],
		['Typical cycle', preview.typical_length ? `${preview.typical_length} days` : 'Automatic']
	]);
</script>

<h3>Backup from {new Date(preview.created_at).toLocaleDateString(locale, { dateStyle: 'medium' })}</h3>
<dl>
	{#each rows as [name, value] (name)}
		<div><dt>{name}</dt><dd>{value}</dd></div>
	{/each}
</dl>

<style>
	dl { margin: 0; padding: 6px 16px; background: var(--surface); border-radius: 20px; }
	div { display: flex; justify-content: space-between; gap: 10px; padding: 9px 0; }
	div + div { border-top: 1px solid var(--line); }
	dd { margin: 0; font-weight: 600; font-variant-numeric: tabular-nums; }
</style>
