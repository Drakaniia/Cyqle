<!-- Partner sharing management & invite redemption (roadmap Epic 6.1, spec §3.11). -->
<script lang="ts">
	import Sheet from '#shared/ui/Sheet.svelte';
	import { core, errorText } from '#shared/api/core.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import { t } from '#shared/i18n/index.ts';
	import type {
		Me,
		ShareAction,
		ShareGrant,
		ShareInviteResponse,
		ShareScope,
		SharesList
	} from '#entities/tracking/types.ts';
	import CoupleCard from './CoupleCard.svelte';
	import EditHistory from './EditHistory.svelte';
	import InviteScopes from './InviteScopes.svelte';
	import PartnerIdentitySheet from './PartnerIdentitySheet.svelte';
	import PartnerView from './PartnerView.svelte';

	let {
		open,
		locale = 'en',
		onClose,
		onOpenFullControl
	}: {
		open: boolean;
		locale?: string;
		onClose: () => void;
		onOpenFullControl?: (ownerId: string, name: string | null) => void;
	} = $props();

	const scopeLabels = $derived<{ id: ShareScope; title: string; hint: string }[]>([
		{
			id: 'period_dates',
			title: t('partner.scope.period_dates.title', undefined, locale),
			hint: t('partner.scope.period_dates.hint', undefined, locale)
		},
		{
			id: 'edit_periods',
			title: t('partner.scope.edit_periods.title', undefined, locale),
			hint: t('partner.scope.edit_periods.hint', undefined, locale)
		},
		{
			id: 'pregnancy',
			title: t('partner.scope.pregnancy.title', undefined, locale),
			hint: t('partner.scope.pregnancy.hint', undefined, locale)
		},
		{
			id: 'predictions',
			title: t('partner.scope.predictions.title', undefined, locale),
			hint: t('partner.scope.predictions.hint', undefined, locale)
		},
		{
			id: 'fertile_window',
			title: t('partner.scope.fertile_window.title', undefined, locale),
			hint: t('partner.scope.fertile_window.hint', undefined, locale)
		},
		{
			id: 'full_control',
			title: t('partner.scope.full_control.title', undefined, locale),
			hint: t('partner.scope.full_control.hint', undefined, locale)
		}
	]);

	let data = $state<SharesList | null>(null);
	let selfMe = $state<Me | null>(null);
	let editingSelf = $state(false);
	let loading = $state(false);
	let busy = $state(false);
	let err = $state<string | null>(null);
	let notice = $state<string | null>(null);

	let inviteScopes = $state<ShareScope[]>(['period_dates', 'predictions']);
	let latestInvite = $state<ShareInviteResponse | null>(null);
	let redeemInput = $state('');
	let viewingPartner = $state<ShareGrant | null>(null);

	const partnerNames = $derived(
		Object.fromEntries(
			(data?.owned ?? []).flatMap((g) => {
				const name = g.partner?.display_name?.trim();
				return name ? [[g.id, name]] : [];
			})
		)
	);

	export function backToList() {
		if (editingSelf) {
			editingSelf = false;
			return true;
		}
		if (!viewingPartner) return false;
		viewingPartner = null;
		return true;
	}

	async function refresh() {
		loading = true;
		err = null;
		try {
			const [shares, me] = await Promise.all([
				core.listShares(),
				core.getMe().catch(() => trackingStore.data?.me ?? null)
			]);
			data = shares;
			selfMe = me;
		} catch (e) {
			err = errorText(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (open) {
			viewingPartner = null;
			editingSelf = false;
			latestInvite = null;
			notice = null;
			void refresh();
		}
	});

	function toggled(scopes: ShareScope[], scope: ShareScope): ShareScope[] {
		if (!scopes.includes(scope)) {
			if (scope === 'edit_periods' && !scopes.includes('period_dates')) {
				return [...scopes, 'period_dates', scope];
			}
			return [...scopes, scope];
		}
		const next = scopes.filter(
			(s) => s !== scope && !(scope === 'period_dates' && s === 'edit_periods')
		);
		return next.length ? next : scopes;
	}

	function toggleInviteScope(scope: ShareScope) {
		inviteScopes = toggled(inviteScopes, scope);
		latestInvite = null;
	}

	async function activity(action: ShareAction) {
		busy = true;
		err = notice = null;
		try {
			await core.shareAction(action);
			notice = t(
				action.action === 'undo' ? 'partner.editUndone' : 'partner.checkInAcked',
				undefined,
				locale
			);
			if (action.action === 'undo') await trackingStore.syncNow();
			await refresh();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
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
			notice = t('partner.copied', undefined, locale);
		} catch {
			notice = t('partner.copyFailed', undefined, locale);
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
		const next = toggled(grant.scopes, scope);
		if (next === grant.scopes) return;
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
			notice = t('partner.revoked', undefined, locale);
			await refresh();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	function grantLabel(grant: ShareGrant): string {
		return (
			grant.partner?.display_name?.trim() ||
			t('partner.selectLabel', { id: grant.id.slice(0, 8) }, locale)
		);
	}
</script>

{#if open}
	<Sheet title={t('partner.title', undefined, locale)} {onClose}>
		{#if viewingPartner}
			<PartnerView
				ownerId={viewingPartner.owner_id}
				grantId={viewingPartner.id}
				{locale}
				{selfMe}
				onEditSelf={selfMe ? () => (editingSelf = true) : undefined}
				onOpenFullControl={onOpenFullControl
					? (ownerId, name) => {
							onClose();
							onOpenFullControl(ownerId, name);
						}
					: undefined}
				onBack={backToList}
				onRevoked={() => {
					viewingPartner = null;
					void refresh();
				}}
			/>
		{:else}
			<p class="muted intro">{t('partner.intro', undefined, locale)}</p>

			{#if err}<p class="error" role="alert">{err}</p>{/if}
			{#if notice}<p class="notice" role="status">{notice}</p>{/if}

			<section class="block">
				<div class="grant-head">
					<h3>{t('partner.whoHasAccess', undefined, locale)}</h3>
					<button
						type="button"
						class="link"
						disabled={busy || loading}
						onclick={refresh}
					>
						{t('partner.refresh', undefined, locale)}
					</button>
				</div>
				{#if loading && !data}
					<p class="muted" role="status">{t('partner.loadingShares', undefined, locale)}</p>
				{:else if !data || data.owned.length === 0}
					<p class="muted">{t('partner.noAccess', undefined, locale)}</p>
				{:else}
					{#each data.owned as grant (grant.id)}
						{@const check = data.check_ins.find((c) => c.grant_id === grant.id)}
						<CoupleCard
							me={selfMe?.profile}
							partner={grant.partner}
							{locale}
							disabled={busy || trackingStore.offline}
							onEditSelf={selfMe ? () => (editingSelf = true) : undefined}
						/>
						<article class="grant-card">
							<div class="grant-head">
								<span>{grantLabel(grant)}</span>
								<button
									type="button"
									class="revoke-btn"
									onclick={() => void revoke(grant.id)}
									disabled={busy || trackingStore.offline}
								>
									{t('partner.revoke', undefined, locale)}
								</button>
							</div>
							{#if check && !check.acknowledged}
								<p>{t('partner.checkInMessage', undefined, locale)}</p>
								<button
									type="button"
									class="btn primary"
									disabled={busy}
									onclick={() => activity({ action: 'acknowledge', grant_id: grant.id })}
								>
									{t('partner.acknowledge', undefined, locale)}
								</button>
							{/if}
							<div class="scope-pills">
								{#each scopeLabels as item (item.id)}
									<label class="pill-toggle">
										<input
											type="checkbox"
											checked={grant.scopes.includes(item.id)}
											disabled={busy ||
												trackingStore.offline ||
												(grant.scopes.length === 1 && grant.scopes.includes(item.id))}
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

			{#if data}
				<EditHistory
					edits={data.edits}
					{locale}
					{busy}
					{partnerNames}
					onUndo={(edit_id) => activity({ action: 'undo', edit_id })}
				/>
			{/if}

			<section class="block">
				<h3>{t('partner.createInvite', undefined, locale)}</h3>
				<InviteScopes
					options={scopeLabels}
					selected={inviteScopes}
					{locale}
					onToggle={toggleInviteScope}
				/>
				<button
					type="button"
					class="btn primary"
					onclick={() => void createInvite()}
					disabled={busy || trackingStore.offline}
				>
					{t(busy ? 'partner.creating' : 'partner.createInviteButton', undefined, locale)}
				</button>

				{#if latestInvite}
					<div class="invite-box">
						<code class="invite-url">{latestInvite.invite_url}</code>
						<button
							type="button"
							class="btn"
							onclick={() => void copyInvite(latestInvite!.invite_url)}
						>
							{t('partner.copyLink', undefined, locale)}
						</button>
					</div>
				{/if}
			</section>

			<section class="block">
				<h3>{t('partner.sharedWithYou', undefined, locale)}</h3>
				{#if data && data.received.length > 0}
					{#each data.received as grant (grant.id)}
						<button
							type="button"
							class="btn received-row"
							onclick={() => (viewingPartner = grant)}
						>
							<span>
								{grant.partner?.display_name?.trim() ||
									t('partner.sharedCalendar', undefined, locale)}
							</span>
							<span class="muted">{t('partner.open', undefined, locale)}</span>
						</button>
					{/each}
				{:else}
					<p class="muted">{t('partner.noneSharedWithYou', undefined, locale)}</p>
				{/if}

				<form
					class="redeem-form"
					onsubmit={(e) => {
						e.preventDefault();
						void redeem();
					}}
				>
					<label for="invite-token-input" class="muted">
						{t('partner.inviteLabel', undefined, locale)}
					</label>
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
						{t('partner.acceptInvite', undefined, locale)}
					</button>
				</form>
			</section>
		{/if}
	</Sheet>

	{#if editingSelf && selfMe}
		<PartnerIdentitySheet
			me={selfMe}
			{locale}
			offline={trackingStore.offline}
			onSaved={async (updated) => {
				selfMe = updated;
				notice = t('partner.identitySaved', undefined, locale);
				await trackingStore.syncNow();
			}}
			onClose={() => (editingSelf = false)}
		/>
	{/if}
{/if}

<style>
	.intro { margin: 0; font-size: 0.9rem; }
	.block { display: flex; flex-direction: column; gap: 10px; }
	.invite-box {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 12px;
		background: var(--surface);
		border-radius: 16px;
	}
	.invite-url { word-break: break-all; font-size: 0.85rem; user-select: text; -webkit-user-select: text; }
	.grant-card {
		background: var(--surface);
		border-radius: 16px;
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
	.scope-pills { display: flex; flex-wrap: wrap; gap: 8px; }
	.pill-toggle {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-height: 44px;
		padding: 6px 10px;
		border-radius: 10px;
		background: var(--bg);
		font-size: 0.85rem;
		cursor: pointer;
	}
	.received-row { display: flex; align-items: center; justify-content: space-between; }
	.redeem-form { display: flex; flex-direction: column; gap: 8px; margin-top: 6px; }
	.notice { color: var(--accent); margin: 0; font-weight: 500; }
	.btn { transition: transform 120ms var(--ease-out); }
	.btn:active { transform: scale(0.97); }
</style>
