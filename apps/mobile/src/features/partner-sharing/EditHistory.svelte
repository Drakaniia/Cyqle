<script lang="ts">
	import { formatLongDate } from '#shared/lib/dates.ts';
	import { t } from '#shared/i18n/index.ts';
	import type { PartnerEdit, PartnerPeriod } from '#entities/tracking/types.ts';

	let {
		edits,
		locale = 'en',
		busy,
		partnerNames,
		onUndo
	}: {
		edits: PartnerEdit[];
		locale?: string;
		busy: boolean;
		partnerNames?: Record<string, string>;
		onUndo?: (id: string) => void;
	} = $props();

	function span(period: PartnerPeriod) {
		return (
			formatLongDate(period.start, locale) +
			(period.end
				? ` to ${formatLongDate(period.end, locale)}`
				: `, ${t('partner.noEndDate', undefined, locale).toLowerCase()}`)
		);
	}

	function actorLabel(grantId: string | null) {
		if (!grantId) return t('partner.history.removed', undefined, locale);
		return partnerNames?.[grantId] || t('partner.selectLabel', { id: grantId.slice(0, 8) }, locale);
	}
</script>

{#if edits.length}
	<section class="history">
		<h3>{t(onUndo ? 'partner.history.ownerTitle' : 'partner.history.partnerTitle', undefined, locale)}</h3>
		{#each edits as edit (edit.id)}
			<article>
				<small class="muted">
					{#if onUndo}{actorLabel(edit.grant_id)}, {/if}
					{new Date(edit.created_at * 1000).toLocaleString(locale, {
						dateStyle: 'medium',
						timeStyle: 'short'
					})}
				</small>
				{#if edit.previous}
					<p class="muted">{t('partner.history.was', { range: span(edit.previous) }, locale)}</p>
				{/if}
				<p>
					{t(
						edit.previous ? 'partner.history.changedTo' : 'partner.history.added',
						{ range: span(edit.period) },
						locale
					)}
				</p>
				{#if edit.undone}
					<small class="muted">{t('partner.history.undone', undefined, locale)}</small>
				{:else if onUndo && edit.can_undo}
					<button
						type="button"
						class="link undo"
						disabled={busy}
						onclick={() => onUndo?.(edit.id)}
					>
						{t(edit.previous ? 'partner.history.undoChange' : 'partner.history.undoAdd', undefined, locale)}
					</button>
				{/if}
			</article>
		{/each}
	</section>
{/if}

<style>
	.history { display: grid; gap: 4px; }
	article { display: grid; gap: 4px; border-bottom: 1px solid var(--line); padding-block: 10px; }
	article:last-child { border-bottom: 0; }
	.undo { justify-self: start; }
</style>
