<script lang="ts">
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { diffDays, formatShortDate } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Me } from '#shared/api/core.ts';
	import FertileCard from './FertileCard.svelte';
	import PregnancyCard from './PregnancyCard.svelte';

	let {
		me,
		onOpenLog,
		onOpenMode,
		onOpenReminders,
		onOpenSharing,
		onOpenPrivacy,
		onOpenSettings,
		onSignOut
	}: {
		me: Me | null;
		onOpenLog: (date: string) => void;
		onOpenMode: () => void;
		onOpenReminders: () => void;
		onOpenSharing: () => void;
		onOpenPrivacy: () => void;
		onOpenSettings: () => void;
		onSignOut: () => void;
	} = $props();

	let busy = $state(false);

	const tracking = $derived(trackingStore.data);
	const ongoing = $derived(tracking?.cycles.find((c) => !c.end) ?? null);
	const locale = $derived(me?.locale ?? 'en');
	const mode = $derived(tracking?.current_mode ?? 'period');
	const modeLabelKey = $derived(`mode.${mode}` as MessageKey);

	const forecast = $derived(
		tracking?.prediction && typeof tracking.prediction === 'object' && 'Cycle' in tracking.prediction
			? tracking.prediction.Cycle
			: null
	);

	const pregnant = $derived(
		tracking?.prediction &&
			typeof tracking.prediction === 'object' &&
			'Pregnant' in tracking.prediction
			? tracking.prediction.Pregnant
			: null
	);

	const nextProj = $derived(forecast?.next[0] ?? null);

	async function togglePeriod() {
		if (!tracking || trackingStore.offline) return;
		busy = true;
		if (ongoing) {
			await trackingStore.endPeriod(ongoing.id, ongoing.version, tracking.today);
		} else {
			await trackingStore.startPeriod(tracking.today);
		}
		busy = false;
	}
</script>

<section class="home">
	<header class="top">
		<div>
			<h1>{t('home.title', undefined, locale)}</h1>
			{#if tracking?.synced}
				<p class="muted">{t('home.lastSynced', undefined, locale)}</p>
			{/if}
		</div>
		<div class="top-actions">
			<button type="button" class="mode-trigger" onclick={onOpenMode}>
				{t(modeLabelKey, undefined, locale)}
			</button>
			<button type="button" class="signout" onclick={onOpenReminders}>
				{t('reminders.button', undefined, locale)}
			</button>
			<button type="button" class="signout" onclick={onOpenSharing}>Sharing</button>
			<button type="button" class="signout" onclick={onOpenPrivacy}>Privacy</button>
			<button type="button" class="signout" onclick={onOpenSettings}>
				{t('fertility.settings', undefined, locale)}
			</button>
			<button type="button" class="signout" onclick={onSignOut}>
				{t('home.signOut', undefined, locale)}
			</button>
		</div>
	</header>

	{#if !tracking}
		<p class="muted" role="status">{t('home.loading', undefined, locale)}</p>
	{:else if pregnant}
		<PregnancyCard
			dueDate={pregnant.due_date}
			gestationalAgeDays={pregnant.gestational_age_days}
			today={tracking.today}
			pregnancy={tracking.active_pregnancy}
			{locale}
			onManage={onOpenMode}
		/>

		{#if trackingStore.error}
			<p class="error" role="alert">{trackingStore.error}</p>
		{/if}

		<div class="actions">
			<button type="button" class="btn primary" onclick={() => onOpenLog(tracking.today)}>
				{t('home.logToday', undefined, locale)}
			</button>
		</div>
	{:else}
		{#if mode === 'ttc' && forecast}
			<FertileCard {forecast} {locale} />
		{/if}

		<article class="card">
			{#if forecast}
				<div class="meta-row">
					<span class="cycle-day">
						{t('home.cycleDay', { day: forecast.cycle_day }, locale)}
					</span>
					{#if tracking.phase}
						<span class="phase">{t(`home.phase.${tracking.phase}`, undefined, locale)}</span>
					{/if}
				</div>

				{#if forecast.late_by !== null && forecast.late_by > 0}
					<p class="headline late">
						{t('home.nextPeriod.late', { days: forecast.late_by }, locale)}
					</p>
				{:else if nextProj}
					{@const minDays = Math.max(0, diffDays(tracking.today, nextProj.range[0]))}
					{@const maxDays = Math.max(minDays, diffDays(tracking.today, nextProj.range[1]))}
					<p class="headline">
						{#if minDays === maxDays}
							{t('home.nextPeriod.exact', { days: minDays }, locale)}
						{:else}
							{t('home.nextPeriod.range', { min: minDays, max: maxDays }, locale)}
						{/if}
					</p>
					<p class="muted">
						{t(
							'home.nextPeriod.window',
							{
								start: formatShortDate(nextProj.range[0], locale),
								end: formatShortDate(nextProj.range[1], locale)
							},
							locale
						)}
						· {t(`home.confidence.${forecast.confidence}`, undefined, locale)}
					</p>
				{/if}
			{:else}
				<p class="headline">{t('home.nextPeriod.empty', undefined, locale)}</p>
			{/if}

			{#if mode === 'perimenopause'}
				<p class="muted peri-note">{t('mode.perimenopauseNote', undefined, locale)}</p>
			{/if}
		</article>

		{#if mode === 'period' && forecast}
			<FertileCard {forecast} {locale} />
		{/if}

		{#if ongoing}
			<p class="ongoing">
				{t(
					'home.period.ongoing',
					{ start: formatShortDate(ongoing.start, locale) },
					locale
				)}
			</p>
		{/if}

		{#if trackingStore.error}
			<p class="error" role="alert">{trackingStore.error}</p>
		{/if}

		<div class="actions">
			{#if mode === 'ttc'}
				<button type="button" class="btn primary" onclick={() => onOpenLog(tracking.today)}>
					{t('mode.ttcQuickLog', undefined, locale)}
				</button>
				<button
					type="button"
					class="btn"
					disabled={busy || trackingStore.offline}
					onclick={togglePeriod}
				>
					{ongoing
						? t('home.period.end', undefined, locale)
						: t('home.period.start', undefined, locale)}
				</button>
			{:else}
				<button
					type="button"
					class="btn primary"
					disabled={busy || trackingStore.offline}
					onclick={togglePeriod}
				>
					{ongoing
						? t('home.period.end', undefined, locale)
						: t('home.period.start', undefined, locale)}
				</button>
				<button type="button" class="btn" onclick={() => onOpenLog(tracking.today)}>
					{t('home.logToday', undefined, locale)}
				</button>
			{/if}
		</div>
	{/if}
</section>

<style>
	.home {
		display: flex;
		flex-direction: column;
		gap: 18px;
	}
	.top {
		display: flex;
		justify-content: space-between;
		align-items: flex-start;
		gap: 12px;
	}
	.top-actions {
		display: flex;
		gap: 8px;
		flex-wrap: wrap;
		justify-content: flex-end;
	}
	.mode-trigger {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1.5px solid var(--accent);
		background: color-mix(in srgb, var(--accent) 12%, var(--surface));
		color: var(--text);
		font-weight: 700;
		font-size: 0.88rem;
		cursor: pointer;
	}
	.peri-note {
		font-size: 0.88rem;
		line-height: 1.4;
	}
	.signout {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: transparent;
		color: var(--muted);
		font-weight: 600;
		font-size: 0.9rem;
		transition: transform 120ms var(--ease-out);
	}
	.signout:active {
		transform: scale(0.97);
	}
	.card {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 20px;
		border-radius: var(--radius);
		background: var(--surface);
	}
	.meta-row {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
		align-items: center;
	}
	.cycle-day {
		font-weight: 700;
		color: var(--accent);
	}
	.phase {
		padding: 3px 10px;
		border-radius: 999px;
		background: var(--bg);
		font-size: 0.85rem;
		font-weight: 600;
	}
	.headline {
		margin: 0;
		font-size: 1.45rem;
		line-height: 1.25;
		font-weight: 700;
		letter-spacing: -0.015em;
	}
	.headline.late {
		color: var(--danger);
	}
	.ongoing {
		margin: 0;
		font-weight: 600;
		color: var(--accent);
	}
	.actions {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	p {
		margin: 0;
	}
	@media (prefers-reduced-motion: reduce) {
		.signout:active {
			transform: none;
		}
	}
</style>
