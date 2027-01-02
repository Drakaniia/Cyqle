<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import Thermometer from '@lucide/svelte/icons/thermometer';
	import FlowPicker from './FlowPicker.svelte';
	import SymptomPicker from './SymptomPicker.svelte';
	import { isCoreError } from '#shared/api/core.ts';
	import { symptomLabel, t } from '#shared/i18n/index.ts';
	import { addDays, formatShortDate } from '#shared/lib/dates.ts';
	import { displayTemp, toCelsius } from '#shared/lib/temperature.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type {
		DayLog,
		DayLogPut,
		Flow,
		Mucus,
		Temperature,
		TestResult
	} from '#entities/tracking/types.ts';
	import FertilityFields from './FertilityFields.svelte';

	let {
		date,
		active,
		locale = 'en',
		onDateChange
	}: {
		date: string;
		active: boolean;
		locale?: string;
		onDateChange: (nextDate: string) => void;
	} = $props();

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
	const hasAnyData = $derived(Boolean(existing || existingBbt || existingLh || existingPreg));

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
	$effect(() => {
		if (!savedFlash) return;
		const timer = window.setTimeout(() => savedFlash = false, 1800);
		return () => clearTimeout(timer);
	});
	let confirmClear = $state(false);

	$effect(() => {
		if (!active) confirmClear = false;
	});

	export function changeDate(next: string) {
		if (busy || next === date) return;
		savedFlash = confirmClear = false;
		conflictServer = undefined;
		tagDraft = '';
		onDateChange(next);
	}
	let conflictServer = $state<DayLog | null | undefined>(undefined);
	let loadedKey = $state('');

	$effect(() => {
		const key = `${date}:${existing?.version ?? 0}:${existingBbt?.version ?? 0}:${existingLh?.version ?? 0}:${existingPreg?.version ?? 0}:${unit}`;
		if (!busy && key !== loadedKey && conflictServer === undefined) {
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
			conflictServer = undefined;
		}
	});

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

	const dayLogChanged = $derived(
		flow !== (existing?.flow ?? null) ||
			mucus !== (existing?.mucus ?? null) ||
			note.trim() !== (existing?.note ?? '') ||
			symptoms.length !== (existing?.symptoms?.length ?? 0) ||
			symptoms.some((s) => !(existing?.symptoms ?? []).includes(s)) ||
			tags.length !== (existing?.tags?.length ?? 0) ||
			tags.some((item) => !(existing?.tags ?? []).includes(item))
	);

	function currentKey(): string {
		return `${date}:${existing?.version ?? 0}:${existingBbt?.version ?? 0}:${existingLh?.version ?? 0}:${existingPreg?.version ?? 0}:${unit}`;
	}

	async function saveFertilityWrites(): Promise<boolean> {
		const trimmedTemp = tempDraft.trim();
		const parsedTemp = trimmedTemp === '' ? null : Number(trimmedTemp);
		const validTemp = parsedTemp !== null && Number.isFinite(parsedTemp);
		const bbtChanged =
			validTemp !== Boolean(existingBbt) ||
			(existingBbt !== null &&
				validTemp &&
				(Math.abs(toCelsius(parsedTemp, unit) - existingBbt.celsius) > 0.005 ||
					(timeDraft.trim() || null) !== (existingBbt.time ?? null) ||
					disturbed !== existingBbt.disturbed));

		if (bbtChanged) {
			const payload = validTemp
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
		if (trackingStore.offline || busy) return;
		if (tagDraft.trim()) addTag();
		busy = true;
		savedFlash = false;
		const version = overrideVersion ?? existing?.version ?? 0;
		try {
			if (dayLogChanged || overrideVersion !== undefined) {
				const dayOk = await trackingStore.saveDayLog(date, version, buildPut());
				if (!dayOk) return;
			}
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
		if (!confirmClear) {
			confirmClear = true;
			return;
		}
		confirmClear = false;
		if (trackingStore.offline || !hasAnyData || busy) return;
		busy = true;
		savedFlash = false;
		try {
			if (existing) {
				const ok = await trackingStore.saveDayLog(date, existing.version, {});
				if (!ok) return;
				flow = mucus = null;
				symptoms = [];
				tags = [];
				note = '';
				tagDraft = '';
			}
			if (existingBbt) {
				const ok = await trackingStore.saveBbt(date, existingBbt.version, null);
				if (!ok) return;
				tempDraft = '';
				timeDraft = '';
				disturbed = false;
			}
			if (existingLh) {
				const ok = await trackingStore.saveTest(date, 'lh', existingLh.version, null);
				if (!ok) return;
				lhResult = null;
			}
			if (existingPreg) {
				const ok = await trackingStore.saveTest(date, 'pregnancy', existingPreg.version, null);
				if (!ok) return;
				pregResult = null;
			}
			conflictServer = undefined;
			savedFlash = true;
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
		loadedKey = currentKey();
		flow = s?.flow ?? null;
		mucus = s?.mucus ?? null;
		symptoms = [...(s?.symptoms ?? [])];
		tags = [...(s?.tags ?? [])];
		note = s?.note ?? '';
	}
</script>

<section class="log" aria-label={t('log.title', undefined, locale)}>
	<header class="log-head">
		<button
			type="button"
			class="icon-btn"
			aria-label="Previous day" disabled={busy}
			onclick={() => changeDate(addDays(date, -1))}
		>
			<ChevronLeft/>
		</button>
		<h1>{t('log.date', { date: formatShortDate(date, locale) }, locale)}</h1>
		<button
			type="button"
			class="icon-btn"
			aria-label="Next day"
			disabled={busy || date >= todayIso}
			onclick={() => changeDate(addDays(date, 1))}
		>
			<ChevronRight/>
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

	{#snippet fertilityFields()}
		<FertilityFields
			{unit}
			{locale}
			disabled={trackingStore.offline || busy}
			bind:tempDraft
			bind:timeDraft
			bind:disturbed
			bind:lhResult
			bind:pregResult
			bind:mucus
		/>
	{/snippet}

	{#if currentMode === 'ttc'}{@render fertilityFields()}{/if}
	{#if currentMode !== 'pregnancy'}
		<FlowPicker bind:flow {locale} disabled={trackingStore.offline || busy}/>
	{/if}
	<SymptomPicker catalog={tracking?.catalog?.items ?? []} bind:symptoms {locale} disabled={trackingStore.offline || busy}/>
	{#if currentMode === 'period'}
		<details>
			<summary><Thermometer size={19}/>{t('log.fertility', undefined, locale)}<ChevronDown size={18}/></summary>
			{@render fertilityFields()}
		</details>
	{/if}

	<div class="group">
		<h2>{t('log.tags', undefined, locale)}</h2>
		<div class="tag-row">
			<input
				type="text" aria-label={t('log.tags', undefined, locale)}
				placeholder={t('log.tags.placeholder', undefined, locale)}
				disabled={trackingStore.offline || busy}
				bind:value={tagDraft}
				onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), addTag())}
			/>
			<button
				type="button"
				class="btn"
				disabled={trackingStore.offline || busy || !tagDraft.trim()}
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
						class="chip"
						aria-label={`Remove ${tag}`}
						disabled={trackingStore.offline || busy}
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
			disabled={trackingStore.offline || busy}
			bind:value={note}
		></textarea>
	</label>

	{#if trackingStore.offline}
		<p class="muted">{t('log.offlineHint', undefined, locale)}</p>
	{/if}
	<div class="bar">
		{#if trackingStore.error}<p class="error" role="alert">{trackingStore.error}</p>{/if}
		<div class="actions">
			{#if hasAnyData && !confirmClear}
				<button type="button" class="btn danger" disabled={busy || trackingStore.offline} onclick={clearDay}>{t('log.clear', undefined, locale)}</button>
			{/if}
			{#if confirmClear}
				<button type="button" class="btn" disabled={busy} onclick={() => confirmClear = false}>{t('common.cancel', undefined, locale)}</button>
				<button type="button" class="btn danger" disabled={busy || trackingStore.offline} onclick={clearDay}>{t('log.confirmClear', undefined, locale)}</button>
			{:else}
				<button type="button" class="btn primary" disabled={busy || trackingStore.offline || conflictServer !== undefined} onclick={() => submit()} aria-live="polite">
					{#if savedFlash}<Check size={20}/>{t('log.saved', undefined, locale)}
					{:else}{busy ? t('log.saving', undefined, locale) : t('log.save', undefined, locale)}{/if}
				</button>
			{/if}
		</div>
	</div>
</section>

<style>
	.log, .conflict, .conflict-actions, .group { display: flex; flex-direction: column; gap: 12px; }
	.log { gap: 24px; }
	.log-head, .tag-row, .actions, summary { display: flex; align-items: center; gap: 10px; }
	.log-head { justify-content: space-between; }
	.log-head button { background: var(--surface); }
	:global([dir=rtl]) .log-head :global(svg) { transform: scaleX(-1); }
	h1 { font-size: 1.7rem; text-align: center; }
	.log :global(h2), .label-head { font: 510 1.42rem var(--display); letter-spacing: -.035em; }
	.log :global(.chips) { display: flex; flex-wrap: wrap; gap: 8px; }
	.log :global(.chip) { min-height: 44px; padding: 8px 15px; background: var(--surface); border-radius: 24px; font-size: .93rem; font-weight: 510; display: inline-flex; align-items: center; gap: 5px; }
	.log :global(.chip[aria-pressed=true]) { background: var(--blush); color: var(--accent); box-shadow: inset 0 0 0 1.5px var(--accent); font-weight: 570; animation: pop 260ms var(--spring); }
	summary { list-style: none; font-weight: 610; padding: 16px; background: var(--ice); border-radius: 16px; cursor: pointer; }
	summary::-webkit-details-marker { display: none; }
	summary :global(svg:last-child) { margin-inline-start: auto; transition: transform 220ms var(--ease-out); }
	details[open] summary :global(svg:last-child) { transform: rotate(180deg); }
	details :global(.group) { margin-top: 20px; }
	.conflict { padding: 16px; border-radius: var(--radius); background: var(--blush); }
	.bar {
		position: sticky;
		bottom: calc(-1 * (var(--nav-height) + 18px));
		z-index: 2;
		margin: 0 calc(-1 * var(--gutter)) calc(-1 * (var(--nav-height) + 18px));
		padding: 12px var(--gutter) calc(var(--nav-height) + 8px);
		background: var(--bg);
		border-top: 1px solid var(--line);
	}
	.actions button { flex: 1; }
	.tag-row button { flex-shrink: 0; }
</style>
