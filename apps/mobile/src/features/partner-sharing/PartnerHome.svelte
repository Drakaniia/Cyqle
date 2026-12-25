<script lang="ts">
	import { onMount } from 'svelte';
	import HeartHandshake from '@lucide/svelte/icons/heart-handshake';
	import Brand from '#shared/ui/Brand.svelte';
	import { core, errorText, isCoreError } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import type { Me, ShareGrant } from '#entities/tracking/types.ts';
	import PartnerIdentitySheet from './PartnerIdentitySheet.svelte';
	import PartnerView from './PartnerView.svelte';

	let {
		invite,
		initial,
		onExit,
		onSignOut,
		onAccepted,
		onExpired,
		onOpenFullControl
	}: {
		invite: string;
		initial: ShareGrant[];
		onExit: () => void;
		onSignOut: () => void;
		onAccepted: () => void;
		onExpired: () => void;
		onOpenFullControl?: (ownerId: string, name: string | null) => void;
	} = $props();

	let input = $state('');
	let grants = $state<ShareGrant[]>([]);
	let active = $state<ShareGrant>();
	let selfMe = $state<Me | null>(null);
	let editingSelf = $state(false);
	let busy = $state(false);
	let error = $state<string | null>(null);
	let join = $state(false);

	const locale = $derived(selfMe?.locale ?? 'en');

	function failed(e: unknown) {
		if (isCoreError(e) && e.kind === 'signed_out') return onExpired();
		error = errorText(e);
	}

	async function loadMe() {
		try {
			selfMe = await core.getMe();
		} catch (e) {
			if (isCoreError(e) && e.kind === 'signed_out') onExpired();
		}
	}

	async function refresh(background = false) {
		if (!background) {
			busy = true;
			error = null;
		}
		try {
			const next = (await core.listShares()).received;
			grants = next;
			if (!active || !next.some((g) => g.id === active?.id)) {
				active = next[0];
			}
		} catch (e) {
			if (!background) failed(e);
			else if (isCoreError(e) && e.kind === 'signed_out') onExpired();
		} finally {
			if (!background) busy = false;
		}
	}

	onMount(() => {
		input = invite;
		join = Boolean(invite);
		grants = initial;
		active = grants[0];
		void loadMe();
		if (!active) void refresh(join);
	});

	async function accept() {
		error = null;
		busy = true;
		try {
			const grant = await core.redeemShareInvite(input.trim());
			grants = [grant, ...grants.filter((g) => g.id !== grant.id)];
			active = grant;
			input = '';
			join = false;
			onAccepted();
		} catch (e) {
			if (isCoreError(e) && e.kind === 'api' && e.message === 'Invite Invalid Or Expired') {
				await refresh(true);
				if (active) {
					input = '';
					join = false;
					onAccepted();
					return;
				}
			}
			failed(e);
		} finally {
			busy = false;
		}
	}

	export function canGoBack() {
		return editingSelf || (!busy && (!active || join));
	}

	export function back() {
		if (editingSelf) {
			editingSelf = false;
			return;
		}
		if (active) join = false;
		else onExit();
	}
</script>

<main class="screen">
	<header>
		<Brand />
		<button type="button" class="link" disabled={busy} onclick={onSignOut}>
			{t('home.signOut', undefined, locale)}
		</button>
	</header>

	{#if error}<p role="alert" class="error">{error}</p>{/if}

	{#if !join && active}
		{#if grants.length > 1}
			<label class="field">
				{t('partner.sharedCalendar', undefined, locale)}
				<select
					value={active.id}
					onchange={(e) => (active = grants.find((g) => g.id === e.currentTarget.value))}
				>
					{#each grants as grant (grant.id)}
						<option value={grant.id}>
							{grant.partner?.display_name?.trim() ||
								t('partner.selectLabel', { id: grant.owner_id.slice(0, 8) }, locale)}
						</option>
					{/each}
				</select>
			</label>
		{/if}
		{#key active.id}
			<PartnerView
				ownerId={active.owner_id}
				grantId={active.id}
				{locale}
				{selfMe}
				onEditSelf={selfMe ? () => (editingSelf = true) : undefined}
				{onOpenFullControl}
				onRevoked={() => {
					active = undefined;
					void refresh();
				}}
				{onExpired}
			/>
		{/key}
		<div class="footer-links">
			<button type="button" class="link" onclick={() => (join = true)}>
				{t('partner.useAnotherInvite', undefined, locale)}
			</button>
			<button type="button" class="link" onclick={onExit}>
				{t('partner.ownTracker', undefined, locale)}
			</button>
		</div>
	{:else if busy && !join}
		<p class="muted" role="status">{t('partner.looking', undefined, locale)}</p>
	{:else}
		<div class="spacer"></div>
		<div class="mark" aria-hidden="true"><HeartHandshake size={36} /></div>
		<h1>{t('partner.connectTitle', undefined, locale)}</h1>
		<p>{t('partner.connectBody', undefined, locale)}</p>
		<form
			onsubmit={(e) => {
				e.preventDefault();
				void accept();
			}}
		>
			{#if invite && input === invite && !error}
				<p class="ready">{t('partner.inviteReady', undefined, locale)}</p>
			{:else}
				<label class="field">
					{t('partner.inviteLabel', undefined, locale)}
					<input
						required
						autocomplete="off"
						autocapitalize="none"
						spellcheck="false"
						bind:value={input}
						placeholder={t('partner.invitePlaceholder', undefined, locale)}
					/>
				</label>
			{/if}
			<p class="muted">{t('partner.connectNote', undefined, locale)}</p>
			<button type="submit" class="btn primary" disabled={busy || !input.trim()}>
				{t(busy ? 'partner.connecting' : 'partner.acceptInvite', undefined, locale)}
			</button>
		</form>
		{#if !active}
			<button type="button" class="link" disabled={busy} onclick={() => void refresh()}>
				{t('partner.checkExisting', undefined, locale)}
			</button>
		{/if}
		<button type="button" class="link" disabled={busy} onclick={back}>
			{t('common.back', undefined, locale)}
		</button>
		<div class="spacer"></div>
	{/if}
</main>

{#if editingSelf && selfMe}
	<PartnerIdentitySheet
		me={selfMe}
		{locale}
		onSaved={(updated) => (selfMe = updated)}
		onClose={() => (editingSelf = false)}
	/>
{/if}

<style>
	header { display: flex; align-items: center; justify-content: space-between; }
	form { display: grid; gap: 14px; }
	.ready {
		padding: 12px 14px;
		border-radius: 14px;
		background: var(--lilac);
		font-weight: 600;
	}
	.footer-links { display: grid; gap: 2px; justify-items: center; padding-top: 4px; }
	.mark {
		color: var(--accent);
		background: var(--blush);
		display: grid;
		place-items: center;
		width: 72px;
		height: 72px;
		border-radius: 50%;
	}
	.btn { transition: transform 120ms var(--ease-out); }
	.btn:active { transform: scale(0.97); }
</style>
