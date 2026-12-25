<script lang="ts">
	import type { SessionInfo } from '#shared/api/core.ts';

	let {
		signedIn,
		locale,
		offline,
		busy,
		sessions,
		sessionsLoading,
		onRevokeSession,
		onExportCrashLog,
		onClearCrashLog,
		onExportJson,
		onDeleteAccount
	}: {
		signedIn: boolean;
		locale: string;
		offline: boolean;
		busy: boolean;
		sessions: SessionInfo[];
		sessionsLoading: boolean;
		onRevokeSession: (id: string) => Promise<void>;
		onExportCrashLog: () => Promise<void>;
		onClearCrashLog: () => Promise<void>;
		onExportJson: () => Promise<void>;
		onDeleteAccount: () => Promise<void>;
	} = $props();

	let confirmDelete = $state(false);

	function formatEpoch(secs: number): string {
		return new Date(secs * 1000).toLocaleDateString(locale);
	}
</script>

{#if signedIn}
	<section class="block">
		<h3>Active sessions</h3>
		{#if offline}
			<p class="muted">Connect to the internet to view or revoke other devices.</p>
		{:else if sessionsLoading}
			<p class="muted">Loading sessions…</p>
		{:else if sessions.length === 0}
			<p class="muted">No active sessions found.</p>
		{:else}
			<ul class="session-list">
				{#each sessions as s (s.id)}
					<li class="session-row">
						<div>
							<strong>{s.platform === 'android' ? 'Android' : 'iOS'}</strong>
							{#if s.current}
								<span class="tag">This device</span>
							{/if}
							<p class="muted small">Last active {formatEpoch(s.last_seen)}</p>
						</div>
						{#if !s.current}
							<button
								type="button"
								class="revoke-btn"
								disabled={busy}
								onclick={() => void onRevokeSession(s.id)}
							>
								Revoke
							</button>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
	</section>
{/if}

<section class="block">
	<h3>How your privacy works</h3>
	<div class="card privacy-copy">
		{#if signedIn}
			<p>Your profile and health logs are encrypted on your phone and on our servers.</p>
			<p class="muted">
				Our server holds the keys for predictions, reminders and sync. Someone with access to
				the server and keys, or a valid legal order, could access stored data.
			</p>
		{:else}
			<p>Your guest profile and logs are encrypted on this device.</p>
			<p class="muted">
				Signing in syncs your tracking history. You decide whether to copy your name, picture
				and birth date to the account.
			</p>
		{/if}
	</div>
</section>

<section class="block">
	<h3>Diagnostics</h3>
	<p class="muted">
		Crash logs stay on this device only and never include health data, emails, or tokens.
	</p>
	<div class="icon-row">
		<button type="button" class="btn" disabled={busy} onclick={() => void onExportCrashLog()}>
			Share crash log
		</button>
		<button type="button" class="btn" disabled={busy} onclick={() => void onClearCrashLog()}>
			Clear log
		</button>
	</div>
</section>

{#if signedIn}
	<section class="block">
		<h3>Your data rights</h3>
		<button
			type="button"
			class="btn"
			disabled={busy || offline}
			onclick={() => void onExportJson()}
		>
			Export all data (JSON)
		</button>

		{#if !confirmDelete}
			<button
				type="button"
				class="btn danger-btn"
				disabled={busy || offline}
				onclick={() => (confirmDelete = true)}
			>
				Delete account
			</button>
		{:else}
			<div class="card danger-box">
				<p class="strong">Delete your account permanently?</p>
				<p class="muted">
					Your account is locked immediately, all sessions and partner shares are revoked, your local
					cache is wiped, and server records are hard-deleted within 30 days.
				</p>
				<div class="icon-row">
					<button type="button" class="btn" onclick={() => (confirmDelete = false)}>Cancel</button>
					<button
						type="button"
						class="btn danger-confirm"
						disabled={busy}
						onclick={() => void onDeleteAccount()}
					>
						{busy ? 'Deleting…' : 'Yes, delete'}
					</button>
				</div>
			</div>
		{/if}
	</section>
{/if}

<style>
	h3 {
		margin: 0;
		font-size: 1.2rem;
	}
	p {
		margin: 0;
	}
	.block {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.card {
		background: var(--surface);
		border-radius: 20px;
		padding: 18px;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.strong {
		font-weight: 600;
	}
	.icon-row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 8px;
	}
	.session-list {
		list-style: none;
		padding: 0;
		margin: 0;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.session-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		background: var(--surface);
		border-radius: 12px;
		padding: 12px;
	}
	.small {
		font-size: 0.85rem;
	}
	.tag {
		font-size: 0.78rem;
		font-weight: 600;
		color: var(--accent);
		margin-inline-start: 6px;
	}
	.revoke-btn {
		border: 0;
		background: transparent;
		color: var(--danger);
		font-weight: 600;
		min-height: 44px;
		padding: 0 8px;
	}
	.privacy-copy {
		background: var(--lilac);
		font-size: 0.92rem;
	}
	.danger-btn {
		color: var(--danger);
	}
	.danger-box {
		border: 1px solid var(--danger);
	}
	.danger-confirm {
		background: var(--danger);
		color: var(--bg);
	}
</style>
