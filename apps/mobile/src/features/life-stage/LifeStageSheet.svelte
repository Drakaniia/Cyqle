<script lang="ts">
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { formatShortDate } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type {
		LifeStage,
		LifeStageEntry,
		Pregnancy,
		PregnancyOutcome
	} from '#entities/tracking/types.ts';

	let {
		open,
		currentMode,
		activePregnancy,
		history,
		today,
		lastPeriodStart,
		locale = 'en',
		onClose
	}: {
		open: boolean;
		currentMode: LifeStage;
		activePregnancy: Pregnancy | null;
		history: LifeStageEntry[];
		today: string;
		lastPeriodStart: string | null;
		locale?: string;
		onClose: () => void;
	} = $props();

	const modes: { value: LifeStage; key: MessageKey }[] = [
		{ value: 'period', key: 'mode.period' },
		{ value: 'ttc', key: 'mode.ttc' },
		{ value: 'perimenopause', key: 'mode.perimenopause' },
		{ value: 'pregnancy', key: 'mode.pregnancy' }
	];

	const outcomes: { value: Exclude<PregnancyOutcome, 'ongoing'>; key: MessageKey }[] = [
		{ value: 'birth', key: 'pregnancy.outcome.birth' },
		{ value: 'loss', key: 'pregnancy.outcome.loss' },
		{ value: 'ended', key: 'pregnancy.outcome.ended' }
	];

	let selectedMode = $state<LifeStage>('period');
	let lmpDate = $state('');
	let dueOverride = $state('');
	let endModeOpen = $state(false);
	let endOutcome = $state<Exclude<PregnancyOutcome, 'ongoing'>>('birth');
	let endDate = $state('');
	let nextMode = $state<Exclude<LifeStage, 'pregnancy'>>('period');
	let excludeCycle = $state(true);
	let busy = $state(false);

	$effect(() => {
		if (open) {
			selectedMode = currentMode;
			lmpDate = activePregnancy?.lmp_date ?? lastPeriodStart ?? today;
			dueOverride = activePregnancy?.due_override ?? '';
			endModeOpen = false;
			endOutcome = 'birth';
			endDate = today;
			nextMode = 'period';
			excludeCycle = true;
		}
	});

	function handleKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.preventDefault();
			onClose();
		}
	}

	async function saveSwitch() {
		if (trackingStore.offline || busy) return;
		if (selectedMode === 'pregnancy' && !lmpDate) return;
		busy = true;
		const ok =
			selectedMode === 'pregnancy'
				? await trackingStore.startPregnancy(lmpDate, dueOverride || null, today)
				: await trackingStore.switchLifeStage(selectedMode, today);
		busy = false;
		if (ok) onClose();
	}

	async function savePregnancyDates() {
		if (!activePregnancy || trackingStore.offline || busy) return;
		busy = true;
		const ok = await trackingStore.updatePregnancy(activePregnancy.id, activePregnancy.version, {
			lmp_date: lmpDate,
			due_override: dueOverride || null
		});
		busy = false;
		if (ok) onClose();
	}

	async function endPregnancy() {
		if (!activePregnancy || trackingStore.offline || busy) return;
		busy = true;
		const ok = await trackingStore.updatePregnancy(activePregnancy.id, activePregnancy.version, {
			outcome: endOutcome,
			ended_on: endDate || today,
			next_mode: nextMode,
			exclude_affected_cycle: excludeCycle
		});
		busy = false;
		if (ok) onClose();
	}

	function modeKey(mode: LifeStage): MessageKey {
		return `mode.${mode}` as MessageKey;
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
	<div class="backdrop" role="presentation" onclick={onClose}>
		<div
			class="sheet"
			role="dialog"
			aria-modal="true"
			aria-labelledby="life-stage-title"
			tabindex="-1"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.stopPropagation()}
		>
			<header class="sheet-head">
				<h2 id="life-stage-title">{t('mode.title', undefined, locale)}</h2>
				<button type="button" class="close-btn" onclick={onClose}>
					{t('settings.close', undefined, locale)}
				</button>
			</header>

			{#if activePregnancy}
				<div class="section">
					<p class="muted hint">{t('pregnancy.pausedNote', undefined, locale)}</p>

					<label class="field">
						<span class="label">{t('pregnancy.lmpLabel', undefined, locale)}</span>
						<input
							type="date"
							class="input"
							max={today}
							bind:value={lmpDate}
							disabled={trackingStore.offline}
						/>
					</label>

					<label class="field">
						<span class="label">{t('pregnancy.dueOverrideLabel', undefined, locale)}</span>
						<span class="muted hint">{t('pregnancy.dueOverrideHint', undefined, locale)}</span>
						<input
							type="date"
							class="input"
							bind:value={dueOverride}
							disabled={trackingStore.offline}
						/>
					</label>

					<button
						type="button"
						class="btn primary"
						disabled={busy || trackingStore.offline || !lmpDate}
						onclick={savePregnancyDates}
					>
						{busy ? t('mode.saving', undefined, locale) : t('pregnancy.updateDates', undefined, locale)}
					</button>
				</div>

				<div class="divider"></div>

				<div class="section">
					{#if !endModeOpen}
						<button
							type="button"
							class="btn"
							disabled={trackingStore.offline}
							onclick={() => (endModeOpen = true)}
						>
							{t('pregnancy.endTitle', undefined, locale)}
						</button>
					{:else}
						<h3>{t('pregnancy.endTitle', undefined, locale)}</h3>

						<label class="field">
							<span class="label">{t('pregnancy.outcomeLabel', undefined, locale)}</span>
							<select class="input" bind:value={endOutcome} disabled={trackingStore.offline}>
								{#each outcomes as item (item.value)}
									<option value={item.value}>{t(item.key, undefined, locale)}</option>
								{/each}
							</select>
						</label>

						<label class="field">
							<span class="label">{t('pregnancy.endDateLabel', undefined, locale)}</span>
							<input
								type="date"
								class="input"
								min={activePregnancy.lmp_date}
								max={today}
								bind:value={endDate}
								disabled={trackingStore.offline}
							/>
						</label>

						<label class="field">
							<span class="label">{t('pregnancy.nextModeLabel', undefined, locale)}</span>
							<select class="input" bind:value={nextMode} disabled={trackingStore.offline}>
								<option value="period">{t('mode.period', undefined, locale)}</option>
								<option value="ttc">{t('mode.ttc', undefined, locale)}</option>
								<option value="perimenopause">{t('mode.perimenopause', undefined, locale)}</option>
							</select>
						</label>

						<label class="check-row">
							<input
								type="checkbox"
								bind:checked={excludeCycle}
								disabled={trackingStore.offline}
							/>
							<span>{t('pregnancy.excludeCycle', undefined, locale)}</span>
						</label>

						<button
							type="button"
							class="btn primary"
							disabled={busy || trackingStore.offline}
							onclick={endPregnancy}
						>
							{busy ? t('mode.saving', undefined, locale) : t('pregnancy.endAction', undefined, locale)}
						</button>
					{/if}
				</div>
			{:else}
				<p class="muted hint">{t('mode.switchHint', undefined, locale)}</p>

				<div class="mode-grid" role="radiogroup" aria-label={t('mode.title', undefined, locale)}>
					{#each modes as item (item.value)}
						<button
							type="button"
							role="radio"
							aria-checked={selectedMode === item.value}
							class="mode-btn"
							disabled={trackingStore.offline}
							onclick={() => (selectedMode = item.value)}
						>
							{t(item.key, undefined, locale)}
						</button>
					{/each}
				</div>

				{#if selectedMode === 'pregnancy'}
					<div class="section">
						<label class="field">
							<span class="label">{t('pregnancy.lmpLabel', undefined, locale)}</span>
							<input
								type="date"
								class="input"
								max={today}
								bind:value={lmpDate}
								disabled={trackingStore.offline}
							/>
						</label>
						<label class="field">
							<span class="label">{t('pregnancy.dueOverrideLabel', undefined, locale)}</span>
							<span class="muted hint">{t('pregnancy.dueOverrideHint', undefined, locale)}</span>
							<input
								type="date"
								class="input"
								bind:value={dueOverride}
								disabled={trackingStore.offline}
							/>
						</label>
					</div>
				{/if}

				<button
					type="button"
					class="btn primary"
					disabled={busy ||
						trackingStore.offline ||
						(selectedMode === currentMode && selectedMode !== 'pregnancy') ||
						(selectedMode === 'pregnancy' && !lmpDate)}
					onclick={saveSwitch}
				>
					{#if busy}
						{t('mode.saving', undefined, locale)}
					{:else if selectedMode === 'pregnancy'}
						{t('pregnancy.startAction', undefined, locale)}
					{:else}
						{t('mode.save', undefined, locale)}
					{/if}
				</button>
			{/if}

			{#if trackingStore.error}
				<p class="error" role="alert">{trackingStore.error}</p>
			{/if}

			{#if history.length > 0}
				<div class="divider"></div>
				<div class="section">
					<h3>{t('mode.historyTitle', undefined, locale)}</h3>
					<ul class="history-list">
						{#each [...history].reverse() as item (item.id)}
							<li>
								<strong>{t(modeKey(item.mode), undefined, locale)}</strong>
								<span class="muted">
									{t('mode.since', { date: formatShortDate(item.started_on, locale) }, locale)}
								</span>
							</li>
						{/each}
					</ul>
				</div>
			{/if}
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(14, 14, 17, 0.56);
		display: flex;
		align-items: flex-end;
		justify-content: center;
		z-index: 40;
		padding: 16px;
	}
	.sheet {
		width: 100%;
		max-width: 480px;
		max-height: 88dvh;
		overflow-y: auto;
		background: var(--bg);
		color: var(--text);
		border-radius: 20px;
		padding: 20px;
		display: flex;
		flex-direction: column;
		gap: 14px;
		box-shadow: 0 12px 36px rgba(0, 0, 0, 0.25);
	}
	.sheet-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	h2,
	h3 {
		margin: 0;
	}
	h2 {
		font-size: 1.2rem;
	}
	h3 {
		font-size: 1rem;
	}
	.close-btn {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: transparent;
		color: var(--text);
		font-weight: 600;
		cursor: pointer;
	}
	.section {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.mode-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 8px;
	}
	.mode-btn {
		min-height: 48px;
		padding: 10px 12px;
		border-radius: 12px;
		border: 1.5px solid transparent;
		background: var(--surface);
		color: var(--text);
		font-weight: 600;
		font-size: 0.92rem;
		cursor: pointer;
	}
	.mode-btn[aria-checked='true'] {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 14%, var(--surface));
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.label {
		font-weight: 700;
		font-size: 0.92rem;
	}
	.hint {
		margin: 0;
		font-size: 0.86rem;
	}
	.input {
		min-height: 46px;
		padding: 0 12px;
		border-radius: 12px;
		border: 1.5px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--surface);
		color: var(--text);
		font: inherit;
	}
	.check-row {
		display: flex;
		align-items: center;
		gap: 10px;
		min-height: 44px;
		font-size: 0.92rem;
		cursor: pointer;
	}
	.check-row input {
		width: 20px;
		height: 20px;
	}
	.divider {
		height: 1px;
		background: color-mix(in srgb, var(--muted) 22%, transparent);
	}
	.history-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.history-list li {
		display: flex;
		justify-content: space-between;
		gap: 8px;
		font-size: 0.9rem;
	}
</style>
