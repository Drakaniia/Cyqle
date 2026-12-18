<!-- Partner sharing management & invite redemption (roadmap Epic 6.1, spec §3.11). -->
<script lang="ts">
	import { core, errorText } from '#shared/api/core.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type {
		ShareGrant,
		ShareInviteResponse,
		ShareScope,
		SharesList
	} from '#entities/tracking/types.ts';
	import PartnerView from './PartnerView.svelte';

	let {
		open,
		locale = 'en',
		onClose
	}: {
		open: boolean;
		locale?: string;
		onClose: () => void;
	} = $props();

	const scopeLabels: { id: ShareScope; title: string; hint: string }[] = [
		{ id: 'period_dates', title: 'Period dates', hint: 'Start and end dates of recent periods' },
		{ id: 'predictions', title: 'Next period prediction', hint: 'Cycle day and predicted range' },
		{
			id: 'fertile_window',
			title: 'Fertile window',
			hint: 'Optional estimated fertile window (off by default)'
		}
	];

	let data = $state<SharesList | null>(null);
	let loading = $state(false);
	let busy = $state(false);
	let err = $state<string | null>(null);
	let notice = $state<string | null>(null);

	let inviteScopes = $state<ShareScope[]>(['period_dates', 'predictions']);
	let latestInvite = $state<ShareInviteResponse | null>(null);
	let redeemInput = $state('');
	let viewingPartner = $state<ShareGrant | null>(null);

	async function refresh() {
		loading = true;
		err = null;
		try {
			data = await core.listShares();
		} catch (e) {
			err = errorText(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (open) {
			viewingPartner = null;
			latestInvite = null;
			notice = null;
			void refresh();
		}
	});

	function toggleInviteScope(scope: ShareScope) {
		if (inviteScopes.includes(scope)) {
			if (inviteScopes.length === 1) return;
			inviteScopes = inviteScopes.filter((s) => s !== scope);
		} else {
			inviteScopes = [...inviteScopes, scope];
		}
	}

	async function createInvite() {
		if (trackingStore.offline) return;
		busy = true;
		err = null;
		notice = null;
		try {
			latestInvite = await core.createShareInvite(inviteScopes);
			await refresh();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function copyInvite(url: string) {
		try {
			await navigator.clipboard.writeText(url);
			notice = 'Invite link copied. It works once and expires in 48 hours.';
		} catch {
			notice = 'Copy failed. Select the link text above to copy it.';
		}
	}

	async function redeem() {
		if (trackingStore.offline || !redeemInput.trim()) return;
		busy = true;
		err = null;
		notice = null;
		try {
			const grant = await core.redeemShareInvite(redeemInput.trim());
			redeemInput = '';
			await refresh();
			viewingPartner = grant;
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function toggleGrantScope(grant: ShareGrant, scope: ShareScope) {
		if (trackingStore.offline) return;
		const next = grant.scopes.includes(scope)
			? grant.scopes.filter((s) => s !== scope)
			: [...grant.scopes, scope];
		if (next.length === 0) return;
		busy = true;
		err = null;
		try {
			await core.updateShareScopes(grant.id, next);
			await refresh();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function revoke(id: string) {
		if (trackingStore.offline) return;
		busy = true;
		err = null;
		try {
			await core.revokeShare(id);
			notice = 'Access revoked immediately.';
			await refresh();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	function shortId(id: string): string {
		return id.slice(0, 8);
	}

	function onKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			onClose();
		}
	}
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
	<div class="backdrop" role="presentation" onclick={onClose}>
		<div
			class="sheet"
			role="dialog"
			aria-modal="true"
			aria-label="Partner sharing"
			tabindex="-1"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.stopPropagation()}
		>
			{#if viewingPartner}
				<PartnerView
					ownerId={viewingPartner.owner_id}
					grantId={viewingPartner.id}
					{locale}
					onBack={() => (viewingPartner = null)}
					onRevoked={() => {
						viewingPartner = null;
						void refresh();
					}}
				/>
			{:else}
				<header class="sheet-head">
					<h2>Partner sharing</h2>
					<button type="button" class="link" onclick={onClose}>Done</button>
				</header>

				<p class="muted intro">
					Share a read-only summary. Symptoms, mood, notes, and temperatures are never shared.
				</p>

				{#if err}
					<p class="error" role="alert">{err}</p>
				{/if}
				{#if notice}
					<p class="notice" role="status">{notice}</p>
				{/if}

				<section class="block">
					<h3>Create an invite link</h3>
					<div class="checks">
						{#each scopeLabels as item (item.id)}
							<label class="check-row">
								<input
									type="checkbox"
									checked={inviteScopes.includes(item.id)}
									onchange={() => toggleInviteScope(item.id)}
								/>
								<span>
									<strong>{item.title}</strong>
									<small class="muted">{item.hint}</small>
								</span>
							</label>
						{/each}
					</div>
					<button
						type="button"
						class="btn primary"
						onclick={() => void createInvite()}
						disabled={busy || trackingStore.offline}
					>
						{busy ? 'Creating…' : 'Create single-use invite link'}
					</button>

					{#if latestInvite}
						<div class="invite-box">
							<code class="invite-url">{latestInvite.invite_url}</code>
							<button
								type="button"
								class="btn"
								onclick={() => void copyInvite(latestInvite!.invite_url)}
							>
								Copy link
							</button>
						</div>
					{/if}
				</section>

				<section class="block">
					<h3>Who has access</h3>
					{#if loading && !data}
						<p class="muted">Loading shares…</p>
					{:else if !data || data.owned.length === 0}
						<p class="muted">No one has access to your cycle summary right now.</p>
					{:else}
						{#each data.owned as grant (grant.id)}
							<article class="grant-card">
								<div class="grant-head">
									<span>Partner {shortId(grant.partner_id)}</span>
									<button
										type="button"
										class="revoke-btn"
										onclick={() => void revoke(grant.id)}
										disabled={busy || trackingStore.offline}
									>
										Revoke
									</button>
								</div>
								<div class="scope-pills">
									{#each scopeLabels as item (item.id)}
										<label class="pill-toggle">
											<input
												type="checkbox"
												checked={grant.scopes.includes(item.id)}
												disabled={busy || trackingStore.offline}
												onchange={() => void toggleGrantScope(grant, item.id)}
											/>
											<span>{item.title}</span>
										</label>
									{/each}
								</div>
							</article>
						{/each}
					{/if}
				</section>

				<section class="block">
					<h3>Shared with you</h3>
					{#if data && data.received.length > 0}
						{#each data.received as grant (grant.id)}
							<button
								type="button"
								class="btn received-row"
								onclick={() => (viewingPartner = grant)}
							>
								<span>View summary ({shortId(grant.owner_id)})</span>
								<span class="muted">Open</span>
							</button>
						{/each}
					{:else}
						<p class="muted">No one has shared a summary with you yet.</p>
					{/if}

					<form
						class="redeem-form"
						onsubmit={(e) => {
							e.preventDefault();
							void redeem();
						}}
					>
						<label for="invite-token-input" class="muted">Paste an invite link or code</label>
						<input
							id="invite-token-input"
							type="text"
							bind:value={redeemInput}
							placeholder="cyqle://invite/..."
							autocomplete="off"
						/>
						<button
							type="submit"
							class="btn"
							disabled={busy || trackingStore.offline || !redeemInput.trim()}
						>
							Accept invite
						</button>
					</form>
				</section>
			{/if}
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
		max-height: 88dvh;
		overflow-y: auto;
		background: var(--bg);
		border-radius: 20px 20px 0 0;
		padding: 20px 20px calc(24px + env(safe-area-inset-bottom, 0px));
		display: flex;
		flex-direction: column;
		gap: 18px;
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
	h3 {
		margin: 0;
		font-size: 1rem;
	}
	.intro {
		margin: 0;
		font-size: 0.9rem;
	}
	.block {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.checks {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.check-row {
		display: flex;
		align-items: flex-start;
		gap: 10px;
		padding: 10px 12px;
		background: var(--surface);
		border-radius: 12px;
		cursor: pointer;
	}
	.check-row input {
		margin-top: 4px;
		min-width: 18px;
		min-height: 18px;
	}
	.check-row span {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.invite-box {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 12px;
		background: var(--surface);
		border-radius: 12px;
	}
	.invite-url {
		word-break: break-all;
		font-size: 0.85rem;
		user-select: text;
	}
	.grant-card {
		background: var(--surface);
		border-radius: 12px;
		padding: 12px;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.grant-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		font-weight: 600;
	}
	.revoke-btn {
		border: 0;
		background: transparent;
		color: var(--danger);
		font-weight: 600;
		min-height: 44px;
		padding: 0 8px;
	}
	.scope-pills {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}
	.pill-toggle {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: 6px 10px;
		border-radius: 10px;
		background: var(--bg);
		font-size: 0.85rem;
		cursor: pointer;
	}
	.received-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.redeem-form {
		display: flex;
		flex-direction: column;
		gap: 8px;
		margin-top: 6px;
	}
	.redeem-form input {
		min-height: 44px;
		padding: 0 12px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--surface);
		color: var(--text);
	}
	.error {
		color: var(--danger);
		margin: 0;
	}
	.notice {
		color: var(--accent);
		margin: 0;
		font-weight: 500;
	}
</style>
