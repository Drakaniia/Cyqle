<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import Upload from '@lucide/svelte/icons/upload';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import { core, errorText, type BackupPreview } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import Sheet from '#shared/ui/Sheet.svelte';
	import BackupSummary from './BackupSummary.svelte';

	let { signedIn, locale, onClose, onSaved }: {
		signedIn: boolean;
		locale: string;
		onClose: () => void;
		onSaved: () => void;
	} = $props();

	let step = $state<'choose' | 'export' | 'unlock' | 'review'>('choose');
	let protectedFile = $state(true);
	let password = $state('');
	let repeat = $state('');
	let file = $state('');
	let preview = $state<BackupPreview | null>(null);
	let busy = $state(false);
	let error = $state<string | null>(null);
	let status = $state('');
	const offline = $derived(signedIn && trackingStore.offline);
	const valid = $derived(!protectedFile || (Array.from(password).length >= 8 && password === repeat));

	function reset(message = '') {
		step = 'choose';
		file = password = repeat = '';
		preview = null;
		protectedFile = true;
		status = message;
		error = null;
	}

	async function run(action: () => Promise<void>) {
		if (busy) return;
		busy = true;
		error = null;
		status = '';
		try {
			await action();
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function save() {
		if (!valid) return;
		const saved = await core.exportBackup(protectedFile ? password : null);
		if (saved) reset('Backup saved.');
	}

	async function review() {
		preview = await core.importBackup(file, password || null, null);
		step = 'review';
	}

	async function chooseFile() {
		const selected = await core.pickBackup();
		if (selected === null) return;
		file = selected;
		if (file.startsWith('CYQLE/1/protected\n')) step = 'unlock';
		else await review();
	}

	async function restore() {
		if (!preview || offline) return;
		const result = await core.importBackup(file, password || null, preview.owner);
		await trackingStore.loadCache();
		if (!result.sync_pending) {
			onSaved();
			void core.rescheduleLocalNotifications().catch(() => {});
		}
		reset(result.sync_pending
			? 'Account restored. Sync again to refresh this device.'
			: 'Tracking data restored.');
	}
</script>

<Sheet title={t('profile.backup', undefined, locale)} {onClose}>
	{#if step === 'choose'}
		<p>Back up periods, daily logs, temperatures, tests, life stages, pregnancies and cycle settings. Your profile and reminders stay separate.</p>
		{#if offline}
			<p class="muted">Exports use the last sync on this phone. Connect to restore an account backup.</p>
		{/if}
		<button type="button" class="btn primary" disabled={busy} onclick={() => { reset(); step = 'export'; }}>
			<Download size={19} /> Export backup
		</button>
		<button type="button" class="btn" disabled={busy || offline} onclick={() => run(chooseFile)}>
			<Upload size={19} /> Import .cyqle file
		</button>
	{:else if step === 'export'}
		<label class="protect">
			<input type="checkbox" bind:checked={protectedFile} disabled={busy} />
			Protect with a password
		</label>
		{#if protectedFile}
			<p class="muted">Use at least 8 characters. Cyqle can’t recover a forgotten backup password.</p>
			<label class="field">Backup password
				<input type="password" autocomplete="new-password" bind:value={password} disabled={busy} />
			</label>
			<label class="field">Confirm password
				<input type="password" autocomplete="new-password" bind:value={repeat} disabled={busy} />
			</label>
			{#if repeat && repeat !== password}<p class="error">Passwords don’t match.</p>{/if}
		{:else}
			<p class="warning" role="alert">Anyone with this file can read your health data. Save it somewhere private.</p>
		{/if}
		<button class="btn primary" type="button" disabled={!valid || busy} onclick={() => run(save)}>
			{protectedFile ? 'Save protected backup' : 'Save without encryption'}
		</button>
	{:else if step === 'unlock'}
		<label class="field">Backup password
			<input type="password" autocomplete="off" bind:value={password} disabled={busy} />
		</label>
		<button type="button" class="btn primary" disabled={!password || busy} onclick={() => run(review)}>Preview backup</button>
	{:else if preview}
		<BackupSummary {preview} {locale} />
		<p class="warning">
			{signedIn
				? 'This replaces all tracking history and cycle settings in your account, including on synced devices.'
				: 'This replaces all tracking history and cycle settings on this device.'}
			You can’t undo this.
		</p>
		{#if offline}<p class="muted">Connect to restore this backup.</p>{/if}
		<button type="button" class="btn danger" disabled={busy || offline} onclick={() => run(restore)}>Replace all tracking data</button>
	{/if}
	{#if busy}<p role="status">{step === 'review' ? 'Restoring tracking data…' : step === 'export' ? 'Saving backup…' : 'Opening backup…'}</p>{/if}
	{#if status}<p role="status">{status}</p>{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
	{#if step !== 'choose'}
		<button type="button" class="link" disabled={busy} onclick={() => reset()}>Cancel</button>
	{/if}
</Sheet>

<style>
	.protect { display: flex; gap: 12px; align-items: center; min-height: 48px; font-weight: 600; }
	.warning { color: var(--danger); }
	p { line-height: 1.45; margin: 0; }
</style>
