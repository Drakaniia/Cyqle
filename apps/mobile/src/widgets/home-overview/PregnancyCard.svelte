<script lang="ts">
	import Bloom from '#shared/ui/Bloom.svelte';
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { diffDays, formatShortDate } from '#shared/lib/dates.ts';
	import type { Pregnancy } from '#entities/tracking/types.ts';

	let {
		dueDate,
		gestationalAgeDays,
		today,
		pregnancy,
		locale = 'en',
		onManage
	}: {
		dueDate: string;
		gestationalAgeDays: number;
		today: string;
		pregnancy: Pregnancy | null;
		locale?: string;
		onManage: () => void;
	} = $props();

	const clampedDays = $derived(Math.max(0, gestationalAgeDays));
	const weeks = $derived(Math.floor(clampedDays / 7));
	const days = $derived(clampedDays % 7);
	// ACOG: first trimester through 13w6d, second through 27w6d.
	const trimester = $derived(weeks < 14 ? 1 : weeks < 28 ? 2 : 3);
	const progressPct = $derived(Math.min(100, Math.round((clampedDays / 280) * 100)));
	const daysUntilDue = $derived(diffDays(today, dueDate));

	// Clinical review (roadmap track T2): week-by-week informational copy, non-diagnostic.
	const weekNoteKey = $derived<MessageKey>(
		weeks < 7
			? 'pregnancy.weekNote.early'
			: weeks < 14
				? 'pregnancy.weekNote.first'
				: weeks < 28
					? 'pregnancy.weekNote.second'
					: weeks < 37
						? 'pregnancy.weekNote.third'
						: 'pregnancy.weekNote.fullTerm'
	);
</script>

<article class="preg-card" aria-label={t('pregnancy.title', undefined, locale)}>
	<div class="meta-row">
		<span class="trimester">{t('pregnancy.trimester', { num: trimester }, locale)}</span>
		<span class="muted">
			{#if daysUntilDue >= 0}
				{t('pregnancy.daysLeft', { days: daysUntilDue }, locale)}
			{:else}
				{t('pregnancy.pastDue', { days: Math.abs(daysUntilDue) }, locale)}
			{/if}
		</span>
	</div>

	<div class="bloom"><Bloom size={108} color="#f47b50" detailed/></div>
	<p class="headline">{t('pregnancy.weekDay', { weeks, days }, locale)}</p>

	<p class="due">
		{t('pregnancy.dueDate', { date: formatShortDate(dueDate, locale) }, locale)}
	</p>

	<div
		class="progress-track"
		role="progressbar"
		aria-label={t('pregnancy.title', undefined, locale)}
		aria-valuemin={0}
		aria-valuemax={280}
		aria-valuenow={Math.min(280, clampedDays)}
	>
		<div class="progress-fill" style:width="{progressPct}%"></div>
	</div>

	<p class="note">{t(weekNoteKey, undefined, locale)}</p>
	<p class="muted paused">{t('pregnancy.pausedNote', undefined, locale)}</p>

	{#if pregnancy}
		<button type="button" class="manage-btn" onclick={onManage}>
			{t('pregnancy.manage', undefined, locale)}
		</button>
	{/if}
</article>

<style>
	.preg-card {
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 20px;
		border-radius: var(--radius);
		margin-top: 12px;
		background: var(--lilac);
	}
	.meta-row {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: center;
		gap: 8px;
		font-size: 0.9rem;
	}
	.trimester {
		font-weight: 700;
		color: var(--accent);
	}
	.bloom { display: grid; place-items: center; }
	.bloom, .headline, .due { text-align: center; }
	.headline {
		margin: 0;
		font-size: 2rem;
		line-height: 1.2;
		font-weight: 700;
		letter-spacing: -0.015em;
	}
	.due {
		margin: 0;
		font-weight: 600;
		font-size: 0.95rem;
	}
	.progress-track {
		width: 100%;
		height: 14px;
		border-radius: 999px;
		background: color-mix(in srgb, var(--muted) 22%, transparent);
		overflow: hidden;
	}
	.progress-fill {
		height: 100%;
		border-radius: 999px;
		background: var(--rose);
		animation: grow 620ms var(--spring);
		transform-origin: left;
	}
	.note {
		margin: 0;
		font-size: 0.93rem;
		line-height: 1.45;
	}
	.paused {
		margin: 0;
		font-size: 0.85rem;
	}
	.manage-btn {
		align-self: flex-start;
		min-height: 44px;
		padding: 8px 16px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--bg);
		color: var(--text);
		font-weight: 600;
		font-size: 0.9rem;
		cursor: pointer;
	}
	@keyframes grow { from { transform: scaleX(0); } }
	@media (prefers-reduced-motion: reduce) {
		.progress-fill {
			transition: none;
		}
	}
</style>
