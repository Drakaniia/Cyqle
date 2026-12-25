<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError } from '#shared/api/core.ts';
	import { formatLongDate, formatShortDate } from '#shared/lib/dates.ts';
	import { t } from '#shared/i18n/index.ts';
	import type { Me, PartnerPeriod, PartnerSummary, ShareAction } from '#entities/tracking/types.ts';
	import PeriodDates from '#features/period-dates/PeriodDates.svelte';
	import CoupleCard from './CoupleCard.svelte';
	import EditHistory from './EditHistory.svelte';
	import SharedMonth from './SharedMonth.svelte';
	import Support from './Support.svelte';

	let {
		ownerId,
		grantId,
		locale = 'en',
		selfMe,
		onEditSelf,
		onOpenFullControl,
		onBack,
		onRevoked,
		onExpired
	}: {
		ownerId: string;
		grantId: string;
		locale?: string;
		selfMe?: Me | null;
		onEditSelf?: () => void;
		onOpenFullControl?: (ownerId: string, name: string | null) => void;
		onBack?: () => void;
		onRevoked: () => void;
		onExpired?: () => void;
	} = $props();

	let summary = $state<PartnerSummary>();
	let editing = $state<PartnerPeriod>();
	let busy = $state(false);
	let leaving = $state(false);
	let error = $state<string | null>(null);
	let generation = 0;

	async function load() {
		const request = ++generation;
		error = null;
		try {
			const next = await core.getPartnerSummary(ownerId);
			if (request !== generation) return;
			summary = next;
			if (!next.scopes.includes('edit_periods')) editing = undefined;
		} catch (e) {
			if (request !== generation) return;
			if (isCoreError(e) && e.kind === 'signed_out' && onExpired) return onExpired();
			const keepSummary = isCoreError(e) && e.kind === 'offline' && summary !== undefined;
			if (!keepSummary) {
				summary = undefined;
				editing = undefined;
			}
			error = errorText(e);
			if (isCoreError(e) && e.kind === 'api' && e.message === 'Share Not Found') {
				await core.partnerReminder(false);
			}
		}
	}

	async function change(action?: ShareAction) {
		if (busy) return;
		busy = true;
		error = null;
		try {
			if (!action) {
				await core.revokeShare(grantId);
				await core.partnerReminder(false);
				onRevoked();
				return;
			}
			await core.shareAction(action);
			editing = undefined;
			await load();
		} catch (e) {
			await load();
			error = errorText(e);
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		void load();
		const resume = () => {
			if (!document.hidden && !busy) void load();
		};
		document.addEventListener('visibilitychange', resume);
		window.addEventListener('online', resume);
		return () => {
			generation++;
			document.removeEventListener('visibilitychange', resume);
			window.removeEventListener('online', resume);
		};
	});
</script>

<section class="partner-view" aria-label={t('partner.sharedCalendar', undefined, locale)}>
	<header>
		{#if onBack}
			<button type="button" class="link" onclick={onBack}>{t('common.back', undefined, locale)}</button>
		{/if}
		<h2>{t('partner.sharedCalendar', undefined, locale)}</h2>
		<button type="button" class="link" disabled={busy} onclick={load}>
			{t('partner.refresh', undefined, locale)}
		</button>
	</header>

	{#if error}<p class="error" role="alert">{error}</p>{/if}

	{#if !summary && !error}
		<p class="muted" role="status">{t('partner.loading', undefined, locale)}</p>
	{:else if summary}
		{@const canEdit = summary.scopes.includes('edit_periods')}
		{@const canFullControl = summary.scopes.includes('full_control')}
		{@const ownerName = summary.owner?.display_name?.trim() || null}
		{#if selfMe || summary.owner}
			<CoupleCard
				me={selfMe?.profile}
				partner={summary.owner}
				{locale}
				disabled={busy}
				{onEditSelf}
			/>
		{/if}

		{#if canFullControl && onOpenFullControl}
			<button
				type="button"
				class="btn primary full-control-btn"
				disabled={busy}
				onclick={() => onOpenFullControl(ownerId, ownerName)}
			>
				{ownerName
					? t('partner.openFullControl', { name: ownerName }, locale)
					: t('partner.openFullControlGeneric', undefined, locale)}
			</button>
		{/if}

		<p class="muted access">
			{t(canEdit ? 'partner.accessEditable' : 'partner.accessReadOnly', undefined, locale)}
		</p>

		{#if summary.pregnancy}
			{@const weeks = Math.floor(summary.pregnancy.gestational_age_days / 7)}
			{@const days = summary.pregnancy.gestational_age_days % 7}
			<article class="card pregnancy">
				<h3>{t('partner.pregnancyTitle', undefined, locale)}</h3>
				<p class="hero-num">{t('partner.pregnancyWeekDay', { weeks, days }, locale)}</p>
				<p class="muted">
					{t('partner.dueDate', { date: formatShortDate(summary.pregnancy.due_date, locale) }, locale)}
				</p>
			</article>
		{:else if summary.next_period || summary.cycle_day}
			<article class="card">
				{#if summary.cycle_day}
					<p class="muted">{t('partner.cycleDay', { day: summary.cycle_day }, locale)}</p>
				{/if}
				{#if summary.next_period}
					{#if summary.next_period.late_by && summary.next_period.late_by > 0}
						<p class="hero-num">
							{t('partner.lateBy', { days: summary.next_period.late_by }, locale)}
						</p>
					{:else if summary.next_period.irregular}
						<p class="hero-num">
							{t(
								'partner.nextRange',
								{
									start: formatShortDate(summary.next_period.range[0], locale),
									end: formatShortDate(summary.next_period.range[1], locale)
								},
								locale
							)}
						</p>
					{:else}
						<p class="hero-num">
							{t(
								'partner.nextAround',
								{ date: formatShortDate(summary.next_period.start, locale) },
								locale
							)}
						</p>
						<p class="muted">
							{t(
								'partner.likelyWindow',
								{
									start: formatShortDate(summary.next_period.range[0], locale),
									end: formatShortDate(summary.next_period.range[1], locale)
								},
								locale
							)}
						</p>
					{/if}
				{/if}
			</article>
		{/if}

		{#if summary.fertile_window}
			<article class="card fertile">
				<h3>
					{t(
						summary.fertile_window.precise ? 'partner.fertileTitle' : 'partner.possibleFertile',
						undefined,
						locale
					)}
				</h3>
				<p class="value">
					{t(
						'partner.fertileRange',
						{
							start: formatShortDate(summary.fertile_window.start, locale),
							end: formatShortDate(summary.fertile_window.end, locale)
						},
						locale
					)}
				</p>
				{#if summary.fertile_window.precise && summary.fertile_window.ovulation}
					<p class="muted">
						{t(
							'partner.ovulation',
							{ date: formatShortDate(summary.fertile_window.ovulation, locale) },
							locale
						)}
					</p>
				{/if}
				<p class="muted disclaimer">{t('partner.fertileDisclaimer', undefined, locale)}</p>
			</article>
		{/if}

		{#if summary.periods || summary.next_period || summary.fertile_window}
			<SharedMonth {summary} {locale} />
		{/if}

		{#if summary.periods}
			<section class="periods">
				<header>
					<h3>{t('partner.recentPeriods', undefined, locale)}</h3>
					{#if canEdit && !editing}
						<button
							type="button"
							class="link"
							onclick={() => (editing = { start: summary!.as_of })}
						>
							{t('partner.addPeriod', undefined, locale)}
						</button>
					{/if}
				</header>
				{#if editing && canEdit}
					{@const original = editing}
					<PeriodDates
						initial={original}
						today={summary.as_of}
						{locale}
						{busy}
						onCancel={() => (editing = undefined)}
						onSave={(start, end) =>
							change({
								action: 'save_period',
								owner_id: ownerId,
								grant_id: grantId,
								target: original.target ?? null,
								start,
								end
							})}
					/>
				{:else}
					{#each summary.periods as period (period.start)}
						<div class="row">
							<span>
								{formatLongDate(period.start, locale)} to {period.end
									? formatLongDate(period.end, locale)
									: t('partner.noEndDate', undefined, locale).toLowerCase()}
							</span>
							{#if canEdit && period.target}
								<button type="button" class="link" onclick={() => (editing = period)}>
									{t('partner.edit', undefined, locale)}
								</button>
							{/if}
						</div>
					{:else}
						<p class="muted">{t('partner.noPeriods', undefined, locale)}</p>
					{/each}
				{/if}
			</section>
		{/if}

		<Support
			{summary}
			{locale}
			{busy}
			onSend={() => change({ action: 'check_in', grant_id: grantId })}
		/>
		<EditHistory edits={summary.edits} {locale} {busy} />

		<div class="disconnect">
			<button
				type="button"
				class="btn danger"
				disabled={busy}
				onclick={() => (leaving ? change() : (leaving = true))}
			>
				{t(leaving ? 'partner.confirmDisconnect' : 'partner.disconnect', undefined, locale)}
			</button>
			{#if leaving}
				<button type="button" class="link" onclick={() => (leaving = false)}>
					{t('common.cancel', undefined, locale)}
				</button>
			{/if}
		</div>
	{/if}
</section>

<style>
	.partner-view { display: grid; gap: 16px; }
	header, .row { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
	.access { font-size: 0.92rem; }
	.periods { display: grid; gap: 6px; }
	.row { min-height: 48px; border-bottom: 1px solid var(--line); }
	.row:last-child { border-bottom: 0; }
	.card { padding: 18px; display: grid; gap: 6px; border-radius: var(--radius); background: var(--blush); }
	.fertile { background: var(--ice); }
	.pregnancy { background: var(--lilac); }
	.hero-num, .value { font-size: 1.35rem; line-height: 1.22; font-weight: 660; }
	.disclaimer { font-size: 0.9rem; }
	.disconnect { display: grid; gap: 6px; margin-top: 4px; }
	.btn { transition: transform 120ms var(--ease-out); }
	.btn:active { transform: scale(0.97); }
</style>
