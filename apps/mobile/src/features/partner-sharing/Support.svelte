<script lang="ts">
	import { onMount } from 'svelte';
	import Bell from '@lucide/svelte/icons/bell';
	import { core, errorText } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import type { PartnerSummary } from '#entities/tracking/types.ts';

	let {
		summary,
		locale = 'en',
		busy,
		onSend
	}: {
		summary: PartnerSummary;
		locale?: string;
		busy: boolean;
		onSend: () => void;
	} = $props();

	let reminder = $state(0);
	let saving = $state(false);
	let error = $state<string | null>(null);

	const tipKeys = ['partner.support.tip0', 'partner.support.tip1', 'partner.support.tip2'] as const;
	const check = $derived(summary.check_in);
	const tip = $derived(
		summary.pregnancy
			? t('partner.support.tipPregnancy', undefined, locale)
			: t(tipKeys[Number(summary.as_of.slice(-2)) % tipKeys.length], undefined, locale)
	);

	async function schedule(enable: boolean | null) {
		saving = true;
		error = null;
		try {
			reminder = await core.partnerReminder(enable);
		} catch (e) {
			error = errorText(e);
		} finally {
			saving = false;
		}
	}

	onMount(() => {
		void schedule(null);
	});
</script>

<section class="support">
	<h3>{t('partner.support.title', undefined, locale)}</h3>
	<p class="tip">{tip}</p>
	{#if check && !check.acknowledged}
		<p class="muted">{t('partner.support.sent', undefined, locale)}</p>
	{:else if check && Date.now() - check.sent_at * 1000 < 86400000}
		<p class="muted">{t('partner.support.acked', undefined, locale)}</p>
	{:else}
		<p class="muted quote">{t('partner.checkInMessage', undefined, locale)}</p>
		<button type="button" class="btn primary" disabled={busy} onclick={onSend}>
			{t('partner.support.send', undefined, locale)}
		</button>
	{/if}
	<button
		type="button"
		class="link reminder-btn"
		disabled={saving}
		onclick={() => schedule(!(reminder > Date.now()))}
	>
		<Bell size={17} aria-hidden="true" />
		{t(
			reminder > Date.now() ? 'partner.support.cancelReminder' : 'partner.support.remind',
			undefined,
			locale
		)}
	</button>
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
	.support {
		display: grid;
		gap: 10px;
		padding: 16px;
		border-radius: var(--radius);
		background: var(--surface);
	}
	.tip { line-height: 1.45; }
	.quote { font-size: 0.94rem; }
	.reminder-btn { justify-self: start; }
</style>
