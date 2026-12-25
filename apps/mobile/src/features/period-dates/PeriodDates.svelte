<script lang="ts">
	import { untrack } from 'svelte';
	import { t } from '#shared/i18n/index.ts';

	let {
		initial,
		today,
		locale = 'en',
		busy,
		onSave,
		onCancel
	}: {
		initial: { start: string; end?: string | null };
		today: string;
		locale?: string;
		busy: boolean;
		onSave: (start: string, end: string | null) => void;
		onCancel: () => void;
	} = $props();

	let start = $state(untrack(() => initial.start));
	let end = $state(untrack(() => initial.end ?? ''));
</script>

<form
	onsubmit={(e) => {
		e.preventDefault();
		onSave(start, end || null);
	}}
>
	<label class="field">
		{t('partner.dates.first', undefined, locale)}
		<input required type="date" max={today} bind:value={start} />
	</label>
	<label class="field">
		{t('partner.dates.last', undefined, locale)}
		<input type="date" min={start} max={today} bind:value={end} />
	</label>
	<p class="muted">{t('partner.dates.hint', undefined, locale)}</p>
	<div>
		<button type="button" class="link" disabled={busy} onclick={onCancel}>
			{t('common.cancel', undefined, locale)}
		</button>
		<button type="submit" class="btn primary" disabled={busy || !start}>
			{t(busy ? 'partner.dates.saving' : 'partner.dates.save', undefined, locale)}
		</button>
	</div>
</form>

<style>
	form { display: grid; gap: 12px; min-width: 0; }
	div { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
</style>
