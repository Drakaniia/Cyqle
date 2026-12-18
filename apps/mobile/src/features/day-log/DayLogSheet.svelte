<script lang="ts">
	import { isCoreError } from '#shared/api/core.ts';
	import { symptomLabel, t, type MessageKey } from '#shared/i18n/index.ts';
	import { addDays, formatShortDate } from '#shared/lib/dates.ts';
	import { displayTemp, toCelsius } from '#shared/lib/temperature.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type {
		DayLog,
		DayLogPut,
		Flow,
		Mucus,
		Symptom,
		SymptomCategory,
		Temperature,
		TestResult
	} from '#entities/tracking/types.ts';
	import FertilityFields from './FertilityFields.svelte';

	let {
		date,
		locale = 'en',
		onDateChange
	}: {
		date: string;
		locale?: string;
		onDateChange: (nextDate: string) => void;
	} = $props();

	const flows: { value: Flow | null; key: MessageKey }[] = [
		{ value: null, key: 'log.flow.none' },
		{ value: 'spotting', key: 'log.flow.spotting' },
		{ value: 'light', key: 'log.flow.light' },
		{ value: 'medium', key: 'log.flow.medium' },
		{ value: 'heavy', key: 'log.flow.heavy' }
	];

	const categoryOrder: SymptomCategory[] = [
		'pain',
		'mood',
		'energy',
		'discharge',
		'sleep',
		'digestion',
		'skin',
		'sex_contraception',
		'other'
	];

	const tracking = $derived(trackingStore.data);
	const currentMode = $derived(tracking?.current_mode ?? 'period');
	const todayIso = $derived(tracking?.today ?? new Date().toISOString().slice(0, 10));
	const unit = $derived<Temperature>(tracking?.me?.units.temperature ?? 'c');
	const existing = $derived(tracking?.logs.find((l) => l.date === date) ?? null);
	const existingBbt = $derived(tracking?.bbt.find((b) => b.date === date) ?? null);
	const existingLh = $derived(
		tracking?.tests.find((item) => item.date === date && item.type === 'lh') ?? null
	);
	const existingPreg = $derived(
		tracking?.tests.find((item) => item.date === date && item.type === 'pregnancy') ?? null
	);

	let flow = $state<Flow | null>(null);
	let mucus = $state<Mucus | null>(null);
	let symptoms = $state<string[]>([]);
	let tags = $state<string[]>([]);
	let note = $state('');
	let tagDraft = $state('');
	let tempDraft = $state('');
	let timeDraft = $state('');
	let disturbed = $state(false);
	let lhResult = $state<TestResult | null>(null);
	let pregResult = $state<TestResult | null>(null);
	let busy = $state(false);
	let savedFlash = $state(false);
	let conflictServer = $state<DayLog | null | undefined>(undefined);
	let loadedKey = $state('');

	$effect(() => {
		const key = `${date}:${existing?.version ?? 0}:${existingBbt?.version ?? 0}:${existingLh?.version ?? 0}:${existingPreg?.version ?? 0}:${unit}`;
		if (key !== loadedKey) {
			loadedKey = key;
			flow = existing?.flow ?? null;
			mucus = existing?.mucus ?? null;
			symptoms = [...(existing?.symptoms ?? [])];
			tags = [...(existing?.tags ?? [])];
			note = existing?.note ?? '';
			tempDraft = existingBbt ? displayTemp(existingBbt.celsius, unit).toFixed(2) : '';
			timeDraft = existingBbt?.time ?? '';
			disturbed = existingBbt?.disturbed ?? false;
			lhResult = existingLh?.result ?? null;
			pregResult = existingPreg?.result ?? null;
			savedFlash = false;
			conflictServer = undefined;
		}
	});

	const groupedCatalog = $derived.by(() => {
		const items = (tracking?.catalog?.items ?? []).filter((s) => !s.retired);
		const map: Partial<Record<SymptomCategory, Symptom[]>> = {};
		for (const item of items) {
			(map[item.category] ??= []).push(item);
		}
		return categoryOrder
			.map((cat) => ({
				category: cat,
				items: (map[cat] ?? []).sort((a, b) => a.sort - b.sort)
			}))
			.filter((g) => g.items.length > 0);
	});

	function toggleSymptom(key: string) {
		symptoms = symptoms.includes(key)
			? symptoms.filter((s) => s !== key)
			: [...symptoms, key];
	}

	function addTag() {
		const cleaned = tagDraft.trim();
		if (!cleaned || tags.includes(cleaned)) {
			tagDraft = '';
			return;
		}
		tags = [...tags, cleaned];
		tagDraft = '';
	}

	function removeTag(tag: string) {
		tags = tags.filter((tItem) => tItem !== tag);
	}

	function buildPut(): DayLogPut {
		const trimmedNote = note.trim();
		return {
			...(flow ? { flow } : {}),
			...(mucus ? { mucus } : {}),
			...(symptoms.length ? { symptoms } : {}),
			...(tags.length ? { tags } : {}),
			...(trimmedNote ? { note: trimmedNote } : {})
		};
	}

	async function saveFertilityWrites(): Promise<boolean> {
		const parsedTemp = tempDraft.trim() === '' ? null : Number(tempDraft);
		const bbtChanged =
			(parsedTemp !== null && !Number.isNaN(parsedTemp)) !== Boolean(existingBbt) ||
			(existingBbt !== null &&
				parsedTemp !== null &&
				(Math.abs(toCelsius(parsedTemp, unit) - existingBbt.celsius) > 0.005 ||
					(timeDraft.trim() || null) !== (existingBbt.time ?? null) ||
					disturbed !== existingBbt.disturbed));

		if (bbtChanged) {
			const payload =
				parsedTemp !== null && !Number.isNaN(parsedTemp)
					? {
							celsius: Number(toCelsius(parsedTemp, unit).toFixed(2)),
							...(timeDraft.trim() ? { time: timeDraft.trim().slice(0, 5) } : {}),
							disturbed
						}
					: null;
			const ok = await trackingStore.saveBbt(date, existingBbt?.version ?? 0, payload);
			if (!ok) return false;
		}

		if (lhResult !== (existingLh?.result ?? null)) {
			const ok = await trackingStore.saveTest(date, 'lh', existingLh?.version ?? 0, lhResult);
			if (!ok) return false;
		}

		if (pregResult !== (existingPreg?.result ?? null)) {
			const ok = await trackingStore.saveTest(
				date,
				'pregnancy',
				existingPreg?.version ?? 0,
				pregResult
			);
			if (!ok) return false;
		}
		return true;
	}

	async function submit(overrideVersion?: number) {
		if (trackingStore.offline) return;
		busy = true;
		savedFlash = false;
		const version = overrideVersion ?? existing?.version ?? 0;
		try {
			const dayOk = await trackingStore.saveDayLog(date, version, buildPut());
			if (!dayOk) return;
			const fertOk = await saveFertilityWrites();
			if (fertOk) {
				conflictServer = undefined;
				savedFlash = true;
			}
		} catch (e) {
			if (isCoreError(e) && e.kind === 'conflict') {
				conflictServer = e.message;
			}
		} finally {
			busy = false;
		}
	}

	async function clearDay() {
		if (trackingStore.offline || !existing) return;
		busy = true;
		try {
			const ok = await trackingStore.saveDayLog(date, existing.version, {});
			if (ok) {
				flow = null;
				symptoms = [];
				tags = [];
				note = '';
				savedFlash = true;
			}
		} catch (e) {
			if (isCoreError(e) && e.kind === 'conflict') {
				conflictServer = e.message;
			}
		} finally {
			busy = false;
		}
	}

	function keepTheirs() {
		const s = conflictServer;
		conflictServer = undefined;
		flow = s?.flow ?? null;
		symptoms = [...(s?.symptoms ?? [])];
		tags = [...(s?.tags ?? [])];
		note = s?.note ?? '';
	}
</script>

<section class="log">
	<header class="log-head">
		<button
			type="button"
			class="step-btn"
			aria-label="Previous day"
			onclick={() => onDateChange(addDays(date, -1))}
		>
			‹
		</button>
		<h1>{t('log.date', { date: formatShortDate(date, locale) }, locale)}</h1>
		<button
			type="button"
			class="step-btn"
			aria-label="Next day"
			disabled={date >= todayIso}
			onclick={() => onDateChange(addDays(date, 1))}
		>
			›
		</button>
	</header>

	{#if conflictServer !== undefined}
		<article class="conflict" role="alert">
			<h2>{t('log.conflict.title', undefined, locale)}</h2>
			<p class="muted">
				{t('log.conflict.body', { date: formatShortDate(date, locale) }, locale)}
			</p>
			{#if conflictServer === null}
				<p>{t('log.conflict.theirsDeleted', undefined, locale)}</p>
			{:else}
				<p class="server-preview">
					{conflictServer.flow ?? t('log.flow.none', undefined, locale)}
					{#if conflictServer.symptoms?.length}
						· {conflictServer.symptoms.map((k) => symptomLabel(k, locale)).join(', ')}
					{/if}
				</p>
			{/if}
			<div class="conflict-actions">
				<button
					type="button"
					class="btn primary"
					disabled={busy || trackingStore.offline}
					onclick={() => submit(conflictServer?.version ?? 0)}
				>
					{t('log.conflict.keepMine', undefined, locale)}
				</button>
				<button type="button" class="btn" onclick={keepTheirs}>
					{t('log.conflict.keepTheirs', undefined, locale)}
				</button>
			</div>
		</article>
	{/if}

	{#if currentMode === 'ttc'}
		<FertilityFields
			{unit}
			{locale}
			disabled={trackingStore.offline}
			bind:tempDraft
			bind:timeDraft
			bind:disturbed
			bind:lhResult
			bind:pregResult
			bind:mucus
		/>
	{/if}

	{#if currentMode !== 'pregnancy'}
		<div class="group">
			<h2>{t('log.flow', undefined, locale)}</h2>
			<div class="chips" role="group" aria-label={t('log.flow', undefined, locale)}>
				{#each flows as f (f.key)}
					<button
						type="button"
						class="chip"
						aria-pressed={flow === f.value}
						disabled={trackingStore.offline}
						onclick={() => (flow = f.value)}
					>
						{t(f.key, undefined, locale)}
					</button>
				{/each}
			</div>
		</div>
	{/if}

	{#if currentMode === 'period'}
		<FertilityFields
			{unit}
			{locale}
			disabled={trackingStore.offline}
			bind:tempDraft
			bind:timeDraft
			bind:disturbed
			bind:lhResult
			bind:pregResult
			bind:mucus
		/>
	{/if}

	{#if groupedCatalog.length > 0}
		<div class="group">
			<h2>{t('log.symptoms', undefined, locale)}</h2>
			{#each groupedCatalog as group (group.category)}
				<div class="sub-group">
					<h3>{t(`category.${group.category}` as MessageKey, undefined, locale)}</h3>
					<div class="chips">
						{#each group.items as item (item.key)}
							<button
								type="button"
								class="chip"
								aria-pressed={symptoms.includes(item.key)}
								disabled={trackingStore.offline}
								onclick={() => toggleSymptom(item.key)}
							>
								{symptomLabel(item.key, locale)}
							</button>
						{/each}
					</div>
				</div>
			{/each}
		</div>
	{/if}

	<div class="group">
		<h2>{t('log.tags', undefined, locale)}</h2>
		<div class="tag-row">
			<input
				type="text"
				placeholder={t('log.tags.placeholder', undefined, locale)}
				disabled={trackingStore.offline}
				bind:value={tagDraft}
				onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), addTag())}
			/>
			<button
				type="button"
				class="add-btn"
				disabled={trackingStore.offline || !tagDraft.trim()}
				onclick={addTag}
			>
				{t('log.tags.add', undefined, locale)}
			</button>
		</div>
		{#if tags.length > 0}
			<div class="chips">
				{#each tags as tag (tag)}
					<button
						type="button"
						class="chip active-tag"
						disabled={trackingStore.offline}
						onclick={() => removeTag(tag)}
					>
						{tag} ×
					</button>
				{/each}
			</div>
		{/if}
	</div>

	<label class="group">
		<span class="label-head">{t('log.note', undefined, locale)}</span>
		<textarea
			rows="3"
			placeholder={t('log.note.placeholder', undefined, locale)}
			disabled={trackingStore.offline}
			bind:value={note}
		></textarea>
	</label>

	{#if trackingStore.offline}
		<p class="muted">{t('log.offlineHint', undefined, locale)}</p>
	{/if}
	{#if trackingStore.error}
		<p class="error" role="alert">{trackingStore.error}</p>
	{/if}
	{#if savedFlash}
		<p class="saved" role="status">{t('log.saved', undefined, locale)}</p>
	{/if}

	<div class="actions">
		<button
			type="button"
			class="btn primary"
			disabled={busy || trackingStore.offline}
			onclick={() => submit()}
		>
			{busy ? t('log.saving', undefined, locale) : t('log.save', undefined, locale)}
		</button>
		{#if existing}
			<button
				type="button"
				class="btn"
				disabled={busy || trackingStore.offline}
				onclick={clearDay}
			>
				{t('log.clear', undefined, locale)}
			</button>
		{/if}
	</div>
</section>

<style>
	.log {
		display: flex;
		flex-direction: column;
		gap: 18px;
	}
	.log-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.log-head h1 {
		font-size: 1.35rem;
		text-align: center;
	}
	.step-btn {
		min-width: 44px;
		min-height: 44px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 30%, transparent);
		background: var(--surface);
		color: var(--text);
		font-size: 1.35rem;
		line-height: 1;
	}
	.step-btn:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}
	.group {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	h2,
	.label-head {
		margin: 0;
		font-size: 1rem;
		font-weight: 700;
	}
	h3 {
		margin: 4px 0 0;
		font-size: 0.88rem;
		font-weight: 600;
		color: var(--muted);
	}
	.sub-group {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}
	.chip {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1.5px solid transparent;
		background: var(--surface);
		color: var(--text);
		font-size: 0.92rem;
		font-weight: 500;
		transition:
			transform 110ms var(--ease-out),
			border-color 120ms ease,
			background-color 120ms ease;
	}
	.chip:active {
		transform: scale(0.97);
	}
	.chip[aria-pressed='true'],
	.chip.active-tag {
		border-color: var(--accent);
		background: color-mix(in srgb, var(--accent) 14%, var(--surface));
		font-weight: 600;
	}
	.tag-row {
		display: flex;
		gap: 8px;
	}
	input[type='text'],
	textarea {
		box-sizing: border-box;
		width: 100%;
		padding: 12px 14px;
		border-radius: 12px;
		border: 1.5px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--surface);
		color: var(--text);
		font-family: inherit;
	}
	.add-btn {
		min-height: 44px;
		padding: 0 16px;
		border-radius: 12px;
		border: 0;
		background: var(--surface);
		color: var(--text);
		font-weight: 600;
	}
	.conflict {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 16px;
		border-radius: var(--radius);
		background: var(--surface);
		border: 2px solid var(--danger);
	}
	.conflict h2,
	.conflict p {
		margin: 0;
	}
	.server-preview {
		font-weight: 600;
	}
	.conflict-actions,
	.actions {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.saved {
		margin: 0;
		font-weight: 600;
		color: var(--accent);
	}
	@media (prefers-reduced-motion: reduce) {
		.chip:active {
			transform: none;
		}
	}
</style>
