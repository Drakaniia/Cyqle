<script lang="ts">
	import { t } from '#shared/i18n/index.ts';

	const STALE_SECS = 24 * 60 * 60;

	let {
		offline,
		syncing,
		lastSyncedAt = null,
		locale = 'en',
		onRetry
	}: {
		offline: boolean;
		syncing: boolean;
		lastSyncedAt?: number | null;
		locale?: string;
		onRetry: () => void;
	} = $props();

	let stale = $derived(
		lastSyncedAt !== null && Date.now() / 1000 - lastSyncedAt > STALE_SECS
	);

	function formatSyncTime(secs: number): string {
		try {
			return new Date(secs * 1000).toLocaleString(locale, {
				month: 'short',
				day: 'numeric',
				hour: '2-digit',
				minute: '2-digit'
			});
		} catch {
			return new Date(secs * 1000).toLocaleString();
		}
	}
</script>

{#if offline || stale}
	<div class="banner" class:stale={!offline && stale} role="status" aria-live="polite">
		<svg class="icon" viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
			{#if offline}
				<circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" stroke-width="2" />
				<path d="M6 14 14 6" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
			{:else}
				<circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" stroke-width="2" />
				<path d="M10 6v4l3 2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
			{/if}
		</svg>
		<div class="copy">
			<span class="msg">{offline ? t('offline.banner', undefined, locale) : t('offline.stale', undefined, locale)}</span>
			{#if lastSyncedAt !== null}
				<span class="meta">{t('offline.lastSynced', { when: formatSyncTime(lastSyncedAt) }, locale)}</span>
			{/if}
		</div>
		<button type="button" class="retry" disabled={syncing} onclick={onRetry}>
			{syncing ? t('offline.syncing', undefined, locale) : t('offline.retry', undefined, locale)}
		</button>
	</div>
{/if}

<style>
	.banner {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 10px 14px;
		border-radius: 12px;
		background: var(--surface);
		border: 1.5px solid var(--danger);
		font-size: 0.9rem;
	}
	.banner.stale {
		border-color: var(--muted);
	}
	.icon {
		color: var(--danger);
		flex-shrink: 0;
	}
	.banner.stale .icon {
		color: var(--muted);
	}
	.copy {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.msg {
		line-height: 1.35;
	}
	.meta {
		font-size: 0.8rem;
		color: var(--muted);
	}
	.retry {
		min-height: 44px;
		padding: 6px 12px;
		border-radius: 10px;
		border: 1px solid var(--muted);
		background: var(--bg);
		color: var(--text);
		font-weight: 600;
		font-size: 0.85rem;
		transition: transform 120ms var(--ease-out);
	}
	.retry:active {
		transform: scale(0.97);
	}
	@media (prefers-reduced-motion: reduce) {
		.retry:active {
			transform: none;
		}
	}
</style>
