<script lang="ts">
	import CheckCircle2 from '@lucide/svelte/icons/check-circle-2';
	import Download from '@lucide/svelte/icons/download';
	import ShieldAlert from '@lucide/svelte/icons/shield-alert';
	import Sheet from '#shared/ui/Sheet.svelte';
	import { t } from '#shared/i18n/index.ts';
	import { updater } from './updater.svelte.ts';

	let { locale = 'en' }: { locale?: string } = $props();

	function formatBytes(bytes: number | null | undefined): string {
		if (!bytes || bytes <= 0) return '';
		const mb = bytes / (1024 * 1024);
		return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(mb)} MB`;
	}

	const info = $derived(updater.info);
	const sizeLabel = $derived(formatBytes(info?.sizeBytes));
	const downloadedLabel = $derived(formatBytes(updater.progress.downloaded));
	const totalLabel = $derived(formatBytes(updater.progress.total ?? info?.sizeBytes));
	const percent = $derived(updater.progress.percent ?? null);
</script>

{#if updater.open}
	<Sheet
		title={t(
			updater.status === 'up-to-date' ? 'update.upToDateTitle' : 'update.title',
			undefined,
			locale
		)}
		onClose={() => updater.later()}
	>
		{#if updater.status === 'checking'}
			<p class="muted">{t('update.checking', undefined, locale)}</p>
		{:else if updater.status === 'up-to-date'}
			<div class="state-row">
				<span class="state-icon mint"><CheckCircle2 size={22} aria-hidden="true" /></span>
				<div>
					<strong>{t('update.upToDate', undefined, locale)}</strong>
					{#if info}
						<small class="muted">
							{t('update.currentVersion', { version: info.currentVersion }, locale)}
						</small>
					{/if}
				</div>
			</div>
			<button type="button" class="btn primary" onclick={() => updater.later()}>
				{t('common.done', undefined, locale)}
			</button>
		{:else if updater.status === 'downloading'}
			<div class="version-line">
				<span class="version-icon"><Download size={20} aria-hidden="true" /></span>
				<div class="version-copy">
					<strong>
						{t('update.downloading', { version: info?.latestVersion ?? '' }, locale)}
					</strong>
					<small class="muted">
						{#if totalLabel}
							{downloadedLabel || '0 MB'} / {totalLabel}
							{#if percent !== null} · {percent}%{/if}
						{:else}
							{downloadedLabel}
						{/if}
					</small>
				</div>
			</div>
			<div
				class="progress-track"
				role="progressbar"
				aria-label={t('update.progressLabel', undefined, locale)}
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={percent ?? undefined}
			>
				<div
					class="progress-fill"
					class:indeterminate={percent === null}
					style:width={percent !== null ? `${percent}%` : undefined}
				></div>
			</div>
			<p class="hint muted">{t('update.verifyHint', undefined, locale)}</p>
		{:else if updater.status === 'needs-permission'}
			<div class="state-row">
				<span class="state-icon ice"><ShieldAlert size={22} aria-hidden="true" /></span>
				<div>
					<strong>{t('update.permissionTitle', undefined, locale)}</strong>
					<small class="muted">{t('update.permissionBody', undefined, locale)}</small>
				</div>
			</div>
			<div class="actions">
				<button type="button" class="btn primary" onclick={() => void updater.install()}>
					{t('update.tryInstallAgain', undefined, locale)}
				</button>
				<button type="button" class="btn" onclick={() => updater.later()}>
					{t('update.later', undefined, locale)}
				</button>
			</div>
		{:else if updater.status === 'installing'}
			<p class="muted">{t('update.installerOpened', undefined, locale)}</p>
			<div class="actions">
				<button type="button" class="btn primary" onclick={() => void updater.install()}>
					{t('update.openInstallerAgain', undefined, locale)}
				</button>
				<button type="button" class="btn" onclick={() => updater.later()}>
					{t('common.done', undefined, locale)}
				</button>
			</div>
		{:else if updater.status === 'error'}
			<p class="error" role="alert">{updater.error ?? t('update.errorFallback', undefined, locale)}</p>
			<div class="actions">
				{#if info?.available}
					<button type="button" class="btn primary" onclick={() => void updater.install()}>
						{t('update.retry', undefined, locale)}
					</button>
				{:else}
					<button type="button" class="btn primary" onclick={() => void updater.check({ manual: true })}>
						{t('update.retry', undefined, locale)}
					</button>
				{/if}
				<button type="button" class="btn" onclick={() => updater.later()}>
					{t('update.later', undefined, locale)}
				</button>
			</div>
		{:else if info?.available}
			<div class="version-line">
				<span class="version-icon"><Download size={20} aria-hidden="true" /></span>
				<div class="version-copy">
					<strong>
						{t('update.versionReady', { version: info.latestVersion }, locale)}
					</strong>
					<small class="muted">
						{t('update.fromVersion', { version: info.currentVersion }, locale)}
						{#if sizeLabel} · {sizeLabel}{/if}
					</small>
				</div>
			</div>

			{#if info.releaseNotes.trim()}
				<div class="notes" aria-label={t('update.notesLabel', undefined, locale)}>
					<p>{info.releaseNotes.trim()}</p>
				</div>
			{/if}

			<div class="actions">
				<button type="button" class="btn primary" onclick={() => void updater.install()}>
					{t('update.now', undefined, locale)}
				</button>
				<div class="secondary-actions">
					<button type="button" class="btn" onclick={() => updater.later()}>
						{t('update.later', undefined, locale)}
					</button>
					<button type="button" class="link" onclick={() => updater.skip()}>
						{t('update.skip', undefined, locale)}
					</button>
				</div>
			</div>
		{/if}
	</Sheet>
{/if}

<style>
	.version-line,
	.state-row {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: center;
		gap: 14px;
	}
	.version-icon,
	.state-icon {
		width: 44px;
		height: 44px;
		border-radius: 50%;
		display: grid;
		place-items: center;
		background: var(--blush);
		color: var(--text);
	}
	.state-icon.mint {
		background: color-mix(in srgb, var(--mint) 28%, var(--bg));
	}
	.state-icon.ice {
		background: var(--ice);
	}
	.version-copy strong,
	.state-row strong {
		display: block;
		font-size: 1.05rem;
		font-weight: 660;
	}
	.version-copy small,
	.state-row small {
		display: block;
		font-size: 0.88rem;
		margin-top: 2px;
	}
	.notes {
		max-height: 180px;
		overflow-y: auto;
		padding: 14px 16px;
		border-radius: 18px;
		background: var(--surface);
		border: 1px solid var(--line);
		white-space: pre-wrap;
		font-size: 0.9rem;
		line-height: 1.45;
	}
	.progress-track {
		width: 100%;
		height: 10px;
		border-radius: 999px;
		background: var(--surface);
		border: 1px solid var(--line);
		overflow: hidden;
	}
	.progress-fill {
		height: 100%;
		border-radius: inherit;
		background: var(--accent);
		transition: width 140ms var(--ease-out);
	}
	.progress-fill.indeterminate {
		width: 45%;
	}
	.hint {
		font-size: 0.86rem;
	}
	.actions {
		display: grid;
		gap: 10px;
	}
	.secondary-actions {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px;
		align-items: center;
	}
</style>
