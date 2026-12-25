<script lang="ts">
	import { onDestroy, untrack, type Snippet } from 'svelte';
	import type { SettingsPatch } from '#entities/tracking/types.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import { t } from '#shared/i18n/index.ts';
	import Sheet from './Sheet.svelte';

	let {
		title,
		children,
		patch,
		signedIn,
		disabled = false,
		primary = true,
		submitLabel = t('settings.save'),
		onSaved,
		onClose
	}: {
		title: string;
		children: Snippet;
		patch: SettingsPatch;
		signedIn: boolean;
		disabled?: boolean;
		primary?: boolean;
		submitLabel?: string;
		onSaved?: () => void;
		onClose: () => void;
	} = $props();

	const original = untrack(() => signedIn ? trackingStore.data?.me ?? null : null);
	let busy = $state(false);
	let error = $state<string | null>(null);
	let mounted = true;
	const offline = $derived(signedIn && trackingStore.offline);
	onDestroy(() => { mounted = false; });

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (busy || offline || disabled) return;
		busy = true;
		error = null;
		const saved = await trackingStore.saveSettings(patch, original);
		busy = false;
		if (!mounted) return;
		if (saved) {
			onSaved?.();
			onClose();
		} else {
			error = trackingStore.error;
		}
	}
</script>

<Sheet {title} {onClose}>
	<form onsubmit={save}>
		<fieldset disabled={busy}>
			{@render children()}
		</fieldset>
		{#if offline}
			<p role="status" class="muted">{t('settings.offline')}</p>
		{:else if error}
			<p role="alert" class="error">{error}</p>
		{/if}
		<button class="btn" class:primary disabled={disabled || busy || offline} type="submit">
			{busy ? t('settings.saving') : submitLabel}
		</button>
	</form>
</Sheet>

<style>
	form, fieldset { display: grid; gap: 18px; min-width: 0; }
	fieldset { padding: 0; margin: 0; border: 0; }
</style>
