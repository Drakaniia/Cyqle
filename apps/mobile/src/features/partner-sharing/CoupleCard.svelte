<script lang="ts">
	import Pencil from '@lucide/svelte/icons/pencil';
	import ProfileAvatar from '#entities/tracking/ProfileAvatar.svelte';
	import type { PartnerIdentity } from '#entities/tracking/types.ts';
	import { t } from '#shared/i18n/index.ts';

	let {
		me,
		partner,
		locale = 'en',
		disabled = false,
		onEditSelf
	}: {
		me?: PartnerIdentity | null;
		partner?: PartnerIdentity | null;
		locale?: string;
		disabled?: boolean;
		onEditSelf?: () => void;
	} = $props();

	const myName = $derived(me?.display_name?.trim() || t('partner.you', undefined, locale));
	const partnerName = $derived(
		partner?.display_name?.trim() || t('partner.fallback', undefined, locale)
	);
	const partnerMissing = $derived(!partner?.display_name?.trim());
</script>

<section class="couple" aria-label={t('partner.connected', undefined, locale)}>
	<div class="pair">
		<div class="avatar self">
			<ProfileAvatar avatar={me?.avatar} photo={me?.photo} size={52} />
		</div>
		<div class="avatar peer">
			<ProfileAvatar avatar={partner?.avatar ?? 'sky'} photo={partner?.photo} size={52} />
		</div>
		<div class="names">
			<p class="line"><strong>{myName}</strong> &amp; <strong>{partnerName}</strong></p>
			<small class="muted">
				{partnerMissing ? t('partner.noNameYet', undefined, locale) : t('partner.connected', undefined, locale)}
			</small>
		</div>
	</div>
	{#if onEditSelf}
		<button type="button" class="edit-btn" {disabled} onclick={onEditSelf}>
			<Pencil size={16} aria-hidden="true" />
			<span>{t('partner.editIdentity', undefined, locale)}</span>
		</button>
	{/if}
</section>

<style>
	.couple {
		display: grid;
		gap: 12px;
		padding: 16px;
		border-radius: 22px;
		background: var(--lilac);
	}
	.pair {
		display: grid;
		grid-template-columns: auto auto minmax(0, 1fr);
		align-items: center;
	}
	.avatar {
		display: grid;
		place-items: center;
		width: 56px;
		height: 56px;
		border-radius: 50%;
		background: var(--bg);
		border: 2px solid var(--bg);
		overflow: hidden;
	}
	.peer {
		margin-inline-start: -14px;
	}
	.names {
		min-width: 0;
		margin-inline-start: 14px;
		display: grid;
		gap: 2px;
	}
	.line {
		font-size: 1.05rem;
		line-height: 1.25;
		overflow-wrap: anywhere;
	}
	.line strong {
		font-weight: 660;
	}
	small {
		font-size: 0.86rem;
	}
	.edit-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 14px;
		background: var(--bg);
		color: var(--text);
		font-size: 0.92rem;
		font-weight: 600;
		transition: transform 120ms var(--ease-out), background-color 140ms var(--ease-out);
	}
	.edit-btn:active {
		transform: scale(0.97);
	}
</style>
