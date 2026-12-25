<script lang="ts">
	import HeartHandshake from '@lucide/svelte/icons/heart-handshake';
	import { t } from '#shared/i18n/index.ts';

	let {
		name,
		locale = 'en',
		onExit
	}: {
		name: string | null;
		locale?: string;
		onExit: () => void;
	} = $props();
</script>

<div class="partner-banner" role="region" aria-label={t('partner.sharedCalendar', undefined, locale)}>
	<span class="identity">
		<HeartHandshake size={18} aria-hidden="true" />
		<span class="label">
			{name
				? t('partner.controlling', { name }, locale)
				: t('partner.controllingGeneric', undefined, locale)}
		</span>
	</span>
	<button type="button" class="exit" onclick={onExit}>
		{t('partner.exitFullControl', undefined, locale)}
	</button>
</div>

<style>
	.partner-banner {
		position: sticky;
		top: 0;
		z-index: 20;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		min-height: 48px;
		padding: 6px 14px;
		border-radius: 16px;
		background: var(--lilac);
		border: 1px solid var(--line);
		color: var(--text);
		margin-bottom: 4px;
	}
	.identity {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
		font-size: 0.92rem;
		font-weight: 600;
	}
	.label {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.exit {
		min-height: 44px;
		padding: 0 12px;
		border-radius: 12px;
		color: var(--accent);
		font-weight: 650;
		flex-shrink: 0;
	}
</style>
