<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { formatIso } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';

	let { onDone }: { onDone: () => void } = $props();

	let lastStart = $state('');
	let typicalLength = $state('');
	let busy = $state(false);
	let localError = $state<string | null>(null);

	const maxDate = formatIso(new Date());

	async function save() {
		localError = null;
		const trimmed = typicalLength.trim();
		let parsedLen: number | null = null;
		if (trimmed !== '') {
			const n = Number(trimmed);
			if (!Number.isInteger(n) || n < 18 || n > 60) {
				localError = 'Enter a whole number between 18 and 60, or leave it blank.';
				return;
			}
			parsedLen = n;
		}
		if (!lastStart && parsedLen === null) {
			onDone();
			return;
		}
		busy = true;
		const ok = await trackingStore.saveCycleBasics(lastStart || null, parsedLen);
		busy = false;
		if (ok) onDone();
	}
</script>

<h1>{t('onboarding.cycle.title')}</h1>
<p class="muted">{t('onboarding.cycle.body')}</p>

<label class="field">
	<span>{t('onboarding.cycle.lastStart')}</span>
	<input type="date" max={maxDate} bind:value={lastStart} />
</label>

<label class="field">
	<span>{t('onboarding.cycle.typicalLength')}</span>
	<input
		type="number"
		inputmode="numeric"
		min="18"
		max="60"
		placeholder="28"
		bind:value={typicalLength}
	/>
	<span class="hint">{t('onboarding.cycle.typicalHint')}</span>
</label>

<div class="spacer"></div>

{#if localError || trackingStore.error}
	<p class="error" role="alert">{localError ?? trackingStore.error}</p>
{/if}

<button class="btn primary" disabled={busy} onclick={save}>
	{t('onboarding.cycle.save')}
</button>
<button class="btn" disabled={busy} onclick={onDone}>
	{t('onboarding.cycle.skip')}
</button>

<style>
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-weight: 600;
	}
	.field input {
		box-sizing: border-box;
		width: 100%;
		min-height: 48px;
		padding: 10px 14px;
		border-radius: 12px;
		border: 1.5px solid color-mix(in srgb, var(--muted) 40%, transparent);
		background: var(--surface);
		color: var(--text);
		font-weight: 500;
	}
	.hint {
		font-size: 0.85rem;
		font-weight: 400;
		color: var(--muted);
	}
</style>
