<!-- Privacy, App Lock, Discreet Mode, Sessions, Diagnostics, Export & Account Deletion (Epics 6.3-6.5, G4). -->
<script lang="ts">
	import {
		core,
		errorText,
		type AppIcon,
		type DiscreetStatus,
		type LockStatus,
		type SessionInfo
	} from '#shared/api/core.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import AppLockSection from './AppLockSection.svelte';
	import DataRightsSection from './DataRightsSection.svelte';

	let {
		open,
		onClose,
		onLockChanged,
		onAccountDeleted
	}: {
		open: boolean;
		onClose: () => void;
		onLockChanged: (status: LockStatus) => void;
		onAccountDeleted: () => void;
	} = $props();

	let lock = $state<LockStatus | null>(null);
	let discreet = $state<DiscreetStatus | null>(null);
	let sessions = $state<SessionInfo[]>([]);
	let sessionsLoading = $state(false);
	let busy = $state(false);
	let err = $state<string | null>(null);
	let notice = $state<string | null>(null);

	async function loadAll() {
		err = null;
		notice = null;
		try {
			const [l, d] = await Promise.all([core.getLockStatus(), core.getDiscreetStatus()]);
			lock = l;
			discreet = d;
		} catch (e) {
			err = errorText(e);
		}
		if (!trackingStore.offline) {
			sessionsLoading = true;
			try {
				sessions = await core.listSessions();
			} catch (e) {
				err = errorText(e);
			} finally {
				sessionsLoading = false;
			}
		}
	}

	$effect(() => {
		if (open) void loadAll();
	});

	async function enableLock(pin: string, bio: boolean, timeoutSecs: number): Promise<boolean> {
		busy = true;
		err = null;
		notice = null;
		try {
			await core.configureAppLock(true, pin, bio, timeoutSecs);
			const next = await core.getLockStatus();
			lock = next;
			discreet = await core.getDiscreetStatus();
			onLockChanged(next);
			notice = 'App lock enabled. Screen protection is also turned on.';
			return true;
		} catch (e) {
			err = errorText(e);
			return false;
		} finally {
			busy = false;
		}
	}

	async function disableLock(timeoutSecs: number) {
		busy = true;
		err = null;
		notice = null;
		try {
			await core.configureAppLock(false, null, false, timeoutSecs);
			const next = await core.getLockStatus();
			lock = next;
			onLockChanged(next);
			notice = 'App lock turned off.';
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function toggleSecureScreen() {
		if (!discreet) return;
		busy = true;
		err = null;
		try {
			await core.setSecureScreen(!discreet.secureScreen);
			discreet = await core.getDiscreetStatus();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function chooseIcon(icon: AppIcon) {
		busy = true;
		err = null;
		notice = null;
		try {
			await core.setAppIcon(icon);
			discreet = await core.getDiscreetStatus();
			notice =
				icon === 'discreet'
					? 'Discreet icon ("Planner") active. Your home screen may take a moment to update.'
					: 'Default Cyqle icon restored.';
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function revokeSession(id: string) {
		if (trackingStore.offline) return;
		busy = true;
		err = null;
		try {
			await core.revokeSession(id);
			sessions = sessions.filter((s) => s.id !== id);
			notice = 'Session signed out.';
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function exportCrashLog() {
		busy = true;
		err = null;
		notice = null;
		try {
			const shared = await core.exportCrashLog();
			notice = shared
				? 'Sanitized crash log is ready to share.'
				: 'No local crash logs recorded on this device.';
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function clearCrashLog() {
		busy = true;
		err = null;
		notice = null;
		try {
			await core.clearCrashLog();
			notice = 'Local crash log cleared.';
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function exportJson() {
		if (trackingStore.offline) return;
		busy = true;
		err = null;
		notice = null;
		try {
			await core.exportAccountJson();
			notice = 'Your JSON data export is ready to save or share.';
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function runDeleteAccount() {
		if (trackingStore.offline) return;
		busy = true;
		err = null;
		try {
			await core.deleteAccount();
			onAccountDeleted();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	function onKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') onClose();
	}
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
	<div class="backdrop" role="presentation" onclick={onClose}>
		<div
			class="sheet"
			role="dialog"
			aria-modal="true"
			aria-label="Privacy and data controls"
			tabindex="-1"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.stopPropagation()}
		>
			<header class="sheet-head">
				<h2>Privacy and data</h2>
				<button type="button" class="link" onclick={onClose}>Done</button>
			</header>

			{#if err}
				<p class="error" role="alert">{err}</p>
			{/if}
			{#if notice}
				<p class="notice" role="status">{notice}</p>
			{/if}

			<AppLockSection
				{lock}
				{discreet}
				{busy}
				onEnableLock={enableLock}
				onDisableLock={disableLock}
				onToggleSecureScreen={toggleSecureScreen}
				onChooseIcon={chooseIcon}
			/>

			<DataRightsSection
				offline={trackingStore.offline}
				{busy}
				{sessions}
				{sessionsLoading}
				onRevokeSession={revokeSession}
				onExportCrashLog={exportCrashLog}
				onClearCrashLog={clearCrashLog}
				onExportJson={exportJson}
				onDeleteAccount={runDeleteAccount}
			/>
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.45);
		display: flex;
		align-items: flex-end;
		justify-content: center;
		z-index: 40;
	}
	.sheet {
		width: 100%;
		max-width: 480px;
		max-height: 90dvh;
		overflow-y: auto;
		background: var(--bg);
		border-radius: 20px 20px 0 0;
		padding: 20px 20px calc(24px + env(safe-area-inset-bottom, 0px));
		display: flex;
		flex-direction: column;
		gap: 20px;
	}
	.sheet-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	h2 {
		margin: 0;
		font-size: 1.35rem;
	}
	p {
		margin: 0;
	}
	.error {
		color: var(--danger);
	}
	.notice {
		color: var(--accent);
		font-weight: 500;
	}
</style>
