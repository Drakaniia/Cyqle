<script lang="ts">
	import { t } from '#shared/i18n/index.ts';

	let {
		offline,
		syncing,
		onRetry
	}: {
		offline: boolean;
		syncing: boolean;
		onRetry: () => void;
	} = $props();
</script>

{#if offline}
	<div class="banner" role="status" aria-live="polite">
		<span class="dot" aria-hidden="true"></span>
		<span class="msg">{t('offline.banner')}</span>
		<button class="retry" disabled={syncing} onclick={onRetry}>
			{syncing ? t('offline.syncing') : t('offline.retry')}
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
		border: 1.5px solid var(--muted);
		font-size: 0.9rem;
	}
	.dot {
		width: 8px;
		height: 8px;
		border-radius: 999px;
		background: var(--danger);
		flex-shrink: 0;
	}
	.msg {
		flex: 1;
		line-height: 1.35;
	}
	.retry {
		min-height: 36px;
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
