<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { formatShortDate } from '#shared/lib/dates.ts';
	import type { Forecast } from '#entities/tracking/types.ts';

	let {
		forecast,
		locale = 'en'
	}: {
		forecast: Forecast;
		locale?: string;
	} = $props();

	const proj = $derived(forecast.next[0] ?? null);
	const confirmed = $derived(proj ? proj.ovulation_source !== 'Calendar' : false);
</script>

{#if proj}
	<article class="fertile-card">
		<div class="head">
			<h2>
				{proj.precise
					? t('fertility.title', undefined, locale)
					: t('fertility.possible', undefined, locale)}
			</h2>
			<span class="state" class:confirmed>
				{confirmed
					? t('fertility.state.confirmed', undefined, locale)
					: t('fertility.state.estimated', undefined, locale)}
			</span>
		</div>

		<p class="window">
			{t(
				'fertility.window',
				{
					start: formatShortDate(proj.fertile[0], locale),
					end: formatShortDate(proj.fertile[1], locale)
				},
				locale
			)}
		</p>

		{#if proj.precise}
			<p class="detail">
				{t('fertility.ovulation', { date: formatShortDate(proj.ovulation, locale) }, locale)}
				({t(`fertility.source.${proj.ovulation_source}`, undefined, locale)})
			</p>
		{:else}
			<p class="detail muted">{t('fertility.irregularNote', undefined, locale)}</p>
		{/if}

		<p class="disclaimer">{t('fertility.disclaimer', undefined, locale)}</p>
	</article>
{/if}

<style>
	.fertile-card {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 16px 18px;
		border-radius: var(--radius);
		background: var(--surface);
		border: 1.5px solid color-mix(in srgb, var(--accent) 28%, transparent);
	}
	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	h2 {
		margin: 0;
		font-size: 1rem;
		font-weight: 700;
	}
	.state {
		padding: 3px 10px;
		border-radius: 10px;
		background: var(--bg);
		font-size: 0.8rem;
		font-weight: 600;
		color: var(--muted);
	}
	.state.confirmed {
		color: var(--accent);
		border: 1px solid var(--accent);
	}
	.window {
		margin: 0;
		font-size: 1.15rem;
		font-weight: 700;
	}
	.detail {
		margin: 0;
		font-size: 0.92rem;
	}
	.disclaimer {
		margin: 4px 0 0;
		padding-top: 8px;
		border-top: 1px solid color-mix(in srgb, var(--muted) 22%, transparent);
		font-size: 0.82rem;
		color: var(--muted);
	}
</style>
