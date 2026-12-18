<script lang="ts">
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { diffDays, formatShortDate } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Cycle, ExcludeReason } from '#entities/tracking/types.ts';

	let {
		cycles,
		outliers,
		locale = 'en'
	}: {
		cycles: Cycle[];
		outliers: string[];
		locale?: string;
	} = $props();

	const reasons: ExcludeReason[] = [
		'illness',
		'stress',
		'medication',
		'postpartum',
		'pregnancy',
		'other'
	];

	let editingId = $state<string | null>(null);
	let pickedReason = $state<ExcludeReason | ''>('');
	let busyId = $state<string | null>(null);

	const outlierSet = $derived(new Set(outliers));

	const items = $derived.by(() => {
		const sorted = [...cycles].sort((a, b) => a.start.localeCompare(b.start));
		return sorted
			.map((cycle, idx) => {
				const next = sorted[idx + 1];
				const length = next ? diffDays(cycle.start, next.start) : null;
				return {
					cycle,
					length,
					isOutlier: outlierSet.has(cycle.start)
				};
			})
			.reverse();
	});

	async function excludeCycle(cycle: Cycle) {
		if (trackingStore.offline) return;
		busyId = cycle.id;
		const ok = await trackingStore.updateCycleExclusion(
			cycle.id,
			cycle.version,
			true,
			pickedReason || null,
			false
		);
		busyId = null;
		if (ok) {
			editingId = null;
			pickedReason = '';
		}
	}

	async function includeCycle(cycle: Cycle) {
		if (trackingStore.offline) return;
		busyId = cycle.id;
		await trackingStore.updateCycleExclusion(cycle.id, cycle.version, false, null, cycle.keep_outlier);
		busyId = null;
	}

	async function keepReal(cycle: Cycle) {
		if (trackingStore.offline) return;
		busyId = cycle.id;
		await trackingStore.updateCycleExclusion(cycle.id, cycle.version, false, null, true);
		busyId = null;
	}
</script>

<section class="history">
	<h2>{t('history.title', undefined, locale)}</h2>

	{#if items.length === 0}
		<p class="muted">{t('history.empty', undefined, locale)}</p>
	{:else}
		<ul class="list">
			{#each items as item (item.cycle.id)}
				{@const c = item.cycle}
				<li class="row" class:excluded={c.excluded}>
					<div class="row-top">
						<div>
							<p class="dates">
								{formatShortDate(c.start, locale)}
								{#if c.end}
									to {formatShortDate(c.end, locale)}
								{:else}
									({t('history.ongoing', undefined, locale)})
								{/if}
							</p>
							{#if item.length !== null}
								<p class="muted length">
									{t('history.days', { days: item.length }, locale)}
								</p>
							{/if}
						</div>

						{#if c.excluded}
							<span class="tag">
								{t('history.excluded', undefined, locale)}
								{#if c.exclude_reason}
									: {t(`history.reason.${c.exclude_reason}` as MessageKey, undefined, locale)}
								{/if}
							</span>
						{/if}
					</div>

					{#if item.isOutlier && !c.excluded && !c.keep_outlier && item.length !== null}
						<div class="outlier-box" role="status">
							<p>{t('history.outlierBanner', { days: item.length }, locale)}</p>
							<div class="row-actions">
								<button
									type="button"
									class="action-btn"
									disabled={busyId === c.id || trackingStore.offline}
									onclick={() => {
										editingId = c.id;
										pickedReason = c.exclude_reason ?? '';
									}}
								>
									{t('history.exclude', undefined, locale)}
								</button>
								<button
									type="button"
									class="action-btn accent"
									disabled={busyId === c.id || trackingStore.offline}
									onclick={() => keepReal(c)}
								>
									{t('history.keepOutlier', undefined, locale)}
								</button>
							</div>
						</div>
					{:else if c.excluded}
						<div class="row-actions">
							<button
								type="button"
								class="action-btn"
								disabled={busyId === c.id || trackingStore.offline}
								onclick={() => includeCycle(c)}
							>
								{t('history.include', undefined, locale)}
							</button>
						</div>
					{:else if editingId === c.id}
						<div class="reason-form">
							<label class="reason-label" for={`reason-${c.id}`}>
								{t('history.reasonLabel', undefined, locale)}
							</label>
							<select
								id={`reason-${c.id}`}
								class="select"
								bind:value={pickedReason}
								disabled={trackingStore.offline}
							>
								<option value="">None</option>
								{#each reasons as r (r)}
									<option value={r}>
										{t(`history.reason.${r}` as MessageKey, undefined, locale)}
									</option>
								{/each}
							</select>
							<div class="row-actions">
								<button
									type="button"
									class="action-btn accent"
									disabled={busyId === c.id || trackingStore.offline}
									onclick={() => excludeCycle(c)}
								>
									{t('history.exclude', undefined, locale)}
								</button>
								<button
									type="button"
									class="action-btn"
									onclick={() => {
										editingId = null;
										pickedReason = '';
									}}
								>
									{t('settings.close', undefined, locale)}
								</button>
							</div>
						</div>
					{:else if item.length !== null}
						<div class="row-actions">
							<button
								type="button"
								class="action-btn"
								disabled={busyId === c.id || trackingStore.offline}
								onclick={() => {
									editingId = c.id;
									pickedReason = '';
								}}
							>
								{t('history.exclude', undefined, locale)}
							</button>
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	.history {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	h2 {
		margin: 0;
		font-size: 1.05rem;
	}
	.list {
		list-style: none;
		padding: 0;
		margin: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.row {
		padding: 14px 16px;
		border-radius: var(--radius);
		background: var(--surface);
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.row.excluded {
		opacity: 0.78;
		border: 1.5px dashed color-mix(in srgb, var(--muted) 45%, transparent);
	}
	.row-top {
		display: flex;
		justify-content: space-between;
		align-items: flex-start;
		gap: 10px;
	}
	.dates,
	.length,
	.outlier-box p {
		margin: 0;
	}
	.dates {
		font-weight: 600;
	}
	.length {
		font-size: 0.9rem;
	}
	.tag {
		padding: 3px 10px;
		border-radius: 10px;
		background: var(--bg);
		font-size: 0.82rem;
		font-weight: 600;
	}
	.outlier-box {
		padding: 12px;
		border-radius: 12px;
		background: var(--bg);
		border: 1.5px solid var(--accent);
		display: flex;
		flex-direction: column;
		gap: 8px;
		font-size: 0.9rem;
	}
	.reason-form {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.reason-label {
		font-size: 0.86rem;
		font-weight: 600;
		color: var(--muted);
	}
	.select {
		min-height: 44px;
		padding: 0 12px;
		border-radius: 10px;
		border: 1.5px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--bg);
		color: var(--text);
		font: inherit;
	}
	.row-actions {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}
	.action-btn {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 10px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--bg);
		color: var(--text);
		font-size: 0.88rem;
		font-weight: 600;
	}
	.action-btn.accent {
		border-color: var(--accent);
		color: var(--accent);
	}
	.action-btn:disabled {
		opacity: 0.45;
		cursor: not-allowed;
	}
</style>
