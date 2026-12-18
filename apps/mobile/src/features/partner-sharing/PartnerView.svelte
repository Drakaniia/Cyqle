<!-- Lightweight read-only partner view (roadmap Epic 6.1, spec §3.11). -->
<script lang="ts">
	import { core, errorText } from '#shared/api/core.ts';
	import { formatShortDate } from '#shared/lib/dates.ts';
	import type { PartnerSummary } from '#entities/tracking/types.ts';

	let {
		ownerId,
		grantId,
		locale = 'en',
		onBack,
		onRevoked
	}: {
		ownerId: string;
		grantId: string;
		locale?: string;
		onBack: () => void;
		onRevoked: () => void;
	} = $props();

	let summary = $state<PartnerSummary | null>(null);
	let loading = $state(true);
	let busy = $state(false);
	let err = $state<string | null>(null);

	async function loadSummary() {
		loading = true;
		err = null;
		try {
			summary = await core.getPartnerSummary(ownerId);
		} catch (e) {
			err = errorText(e);
			summary = null;
		} finally {
			loading = false;
		}
	}

	async function leaveShare() {
		busy = true;
		err = null;
		try {
			await core.revokeShare(grantId);
			onRevoked();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	$effect(() => {
		if (ownerId) {
			void loadSummary();
		}
	});
</script>

<section class="partner-view" aria-label="Partner summary">
	<header class="head">
		<button type="button" class="link" onclick={onBack}>Back</button>
		<h2>Shared view</h2>
		<button type="button" class="link" onclick={() => void loadSummary()} disabled={loading}>
			Refresh
		</button>
	</header>

	{#if loading}
		<p class="muted" role="status">Loading shared summary…</p>
	{:else if err}
		<div class="card">
			<p class="error" role="alert">{err}</p>
			<button type="button" class="btn" onclick={() => void loadSummary()}>Try again</button>
		</div>
	{:else if summary}
		<p class="muted meta">
			Read-only summary as of {formatShortDate(summary.as_of, locale)}. Symptoms, notes, and
			temperatures are never shared.
		</p>

		{#if summary.pregnancy}
			{@const weeks = Math.floor(summary.pregnancy.gestational_age_days / 7)}
			{@const days = summary.pregnancy.gestational_age_days % 7}
			<article class="card">
				<h3>Pregnancy progress</h3>
				<p class="hero-num">Week {weeks}, day {days}</p>
				<p class="muted">Estimated due date: {formatShortDate(summary.pregnancy.due_date, locale)}</p>
			</article>
		{:else if summary.next_period || summary.cycle_day}
			<article class="card">
				{#if summary.cycle_day}
					<p class="muted">Cycle day {summary.cycle_day}</p>
				{/if}
				{#if summary.next_period}
					{#if summary.next_period.late_by && summary.next_period.late_by > 0}
						<p class="hero-num">Period late by {summary.next_period.late_by} days</p>
					{:else if summary.next_period.irregular}
						<p class="hero-num">
							Next period between {formatShortDate(summary.next_period.range[0], locale)} and
							{formatShortDate(summary.next_period.range[1], locale)}
						</p>
					{:else}
						<p class="hero-num">
							Next period around {formatShortDate(summary.next_period.start, locale)}
						</p>
						<p class="muted">
							Likely window: {formatShortDate(summary.next_period.range[0], locale)} to
							{formatShortDate(summary.next_period.range[1], locale)}
						</p>
					{/if}
				{/if}
			</article>
		{/if}

		{#if summary.fertile_window}
			<article class="card">
				<h3>{summary.fertile_window.precise ? 'Estimated fertile window' : 'Possible fertile days'}</h3>
				<p class="value">
					{formatShortDate(summary.fertile_window.start, locale)} to
					{formatShortDate(summary.fertile_window.end, locale)}
				</p>
				{#if summary.fertile_window.precise && summary.fertile_window.ovulation}
					<p class="muted">
						Estimated ovulation: {formatShortDate(summary.fertile_window.ovulation, locale)}
					</p>
				{/if}
				<p class="muted disclaimer">Informational estimate only. Not a contraceptive method.</p>
			</article>
		{/if}

		{#if summary.periods}
			<article class="card">
				<h3>Recent periods</h3>
				{#if summary.periods.length === 0}
					<p class="muted">No periods logged yet.</p>
				{:else}
					<ul class="period-list">
						{#each summary.periods as p (p.start)}
							<li>
								<span>{formatShortDate(p.start, locale)}</span>
								<span class="muted">
									{p.end ? `to ${formatShortDate(p.end, locale)}` : 'Ongoing'}
								</span>
							</li>
						{/each}
					</ul>
				{/if}
			</article>
		{/if}

		<button type="button" class="btn danger-btn" onclick={() => void leaveShare()} disabled={busy}>
			{busy ? 'Removing…' : 'Remove this shared view'}
		</button>
	{/if}
</section>

<style>
	.partner-view {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	h2 {
		margin: 0;
		font-size: 1.25rem;
	}
	h3 {
		margin: 0 0 6px;
		font-size: 1rem;
	}
	.meta {
		margin: 0;
		font-size: 0.88rem;
	}
	.card {
		background: var(--surface);
		border-radius: var(--radius);
		padding: 16px;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.hero-num {
		margin: 0;
		font-size: 1.3rem;
		font-weight: 700;
		line-height: 1.25;
	}
	.value {
		margin: 0;
		font-weight: 600;
	}
	.disclaimer {
		margin: 4px 0 0;
		font-size: 0.82rem;
	}
	.period-list {
		list-style: none;
		padding: 0;
		margin: 0;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.period-list li {
		display: flex;
		justify-content: space-between;
		gap: 8px;
		font-size: 0.95rem;
	}
	.danger-btn {
		color: var(--danger);
	}
	.error {
		color: var(--danger);
		margin: 0;
	}
</style>
