<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
	import Plus from '@lucide/svelte/icons/plus';
	import Droplet from '@lucide/svelte/icons/droplet';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import { t } from '#shared/i18n/index.ts';
	import { formatShortDate, parseIso } from '#shared/lib/dates.ts';
	import Brand from '#shared/ui/Brand.svelte';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Me } from '#entities/tracking/types.ts';
	import CycleDial from './CycleDial.svelte';
	import WeekStrip from './WeekStrip.svelte';
	import FertileCard from './FertileCard.svelte';
	import PregnancyCard from './PregnancyCard.svelte';

	let { me, onOpenLog, onOpenMode, onOpenReminders, onCalendar, onInsights }: {
		me: Me | null;
		onOpenLog: (date: string) => void;
		onOpenMode: () => void;
		onOpenReminders: () => void;
		onCalendar: (date: string) => void;
		onInsights: () => void;
	} = $props();

	let busy = $state(false);
	const tracking = $derived(trackingStore.data);
	const ongoing = $derived(tracking?.cycles.find(c => !c.end));
	const locale = $derived(tracking?.me?.locale ?? me?.locale ?? 'en');
	const mode = $derived(tracking?.current_mode ?? 'period');
	const prediction = $derived(tracking?.prediction);
	const forecast = $derived(typeof prediction === 'object' && 'Cycle' in prediction ? prediction.Cycle : null);
	const pregnant = $derived(typeof prediction === 'object' && 'Pregnant' in prediction ? prediction.Pregnant : null);
	const next = $derived(forecast?.next[0]);

	async function togglePeriod() {
		if (!tracking || trackingStore.offline || busy) return;
		busy = true;
		if (ongoing) await trackingStore.endPeriod(ongoing.id, ongoing.version, tracking.today);
		else await trackingStore.startPeriod(tracking.today);
		busy = false;
	}
</script>

<section class="home">
	<header>
		<h1><Brand/></h1>
		{#if tracking}
			<button class="month" onclick={() => onCalendar(tracking!.today)}>
				{parseIso(tracking.today).toLocaleDateString(locale, {month: 'long'})}
				<CalendarDays size={19}/>
			</button>
		{/if}
		<button class="icon-btn" aria-label={t('reminders.button')} onclick={onOpenReminders}><Bell size={22}/></button>
	</header>

	{#if trackingStore.error}<p class="error" role="alert">{trackingStore.error}</p>{/if}
	{#if !tracking}
		<p class="muted" role="status">{t('home.loading', undefined, locale)}</p>
	{:else}
		{@const today = tracking.today}
		<WeekStrip {today} {locale} {onCalendar}/>
		<button class="mode" onclick={onOpenMode}>{t(`mode.${mode}`, undefined, locale)}<ChevronDown size={16}/></button>

		{#if pregnant}
			<PregnancyCard dueDate={pregnant.due_date} gestationalAgeDays={pregnant.gestational_age_days}
				{today} pregnancy={tracking.active_pregnancy} {locale} onManage={onOpenMode} />
		{:else if mode === 'pregnancy'}
			<h2>Pregnancy tracking</h2>
			<button class="btn primary" onclick={onOpenMode}>Add pregnancy details</button>
		{:else}
			<CycleDial {forecast} {today} {locale} showFertile={mode !== 'perimenopause'}
				{onInsights} onCalendar={() => onCalendar(today)} />
			{#if ongoing}
				<p class="muted">{t('home.period.ongoing', { start: formatShortDate(ongoing.start, locale) }, locale)}</p>
			{/if}
			<button class="btn primary period" disabled={busy || trackingStore.offline} onclick={togglePeriod}>
				<Droplet size={19} fill="currentColor"/>
				{ongoing ? t('home.period.end') : t('home.period.start')}
			</button>
		{/if}
		{#if mode === 'ttc'}
			<button class="btn" onclick={() => onOpenLog(today)}><Plus size={18}/>{t('mode.ttcQuickLog')}</button>
		{/if}
		{#if mode === 'perimenopause'}<p class="muted">{t('mode.perimenopauseNote')}</p>{/if}

		{#if mode !== 'ttc'}
			<button class="check-in" onclick={() => onOpenLog(today)}>
				<Plus size={19}/>{mode === 'pregnancy' ? t('home.logToday') : t('home.symptoms')}
			</button>
		{/if}

		<div class="section-title">
			<h2>{t('nav.insights')}</h2>
			<button class="link" onclick={onInsights}>{t('home.all')} <ArrowUpRight size={16}/></button>
		</div>
		{#if forecast && next}
			<div class="summaries">
				<button class="summary" onclick={() => onCalendar(next!.start)}>
					<CalendarDays size={23}/>
					<span>{t('home.next')}</span>
					<strong>{formatShortDate(next.range[0],locale)}{#if next.range[0] !== next.range[1]} – {formatShortDate(next.range[1],locale)}{/if}</strong>
					<small>{t(`home.confidence.${forecast.confidence}`, undefined, locale)}</small>
				</button>
				<button class="summary phase" onclick={onInsights}>
					<svg width="28" height="24" viewBox="0 0 28 24" aria-hidden="true"><path d="M2 12Q8 -6 14 12T26 12" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"/></svg>
					<span>{t('common.today')}</span>
					<strong>{tracking.phase ? t(`home.phase.${tracking.phase}`, undefined, locale) : t('home.cycleDay',{day: forecast.cycle_day},locale)}</strong>
					<small>{t('insights.statistics')}</small>
				</button>
			</div>
			{#if mode === 'ttc' || mode === 'period'}<FertileCard {forecast} {locale}/>{/if}
		{:else if mode !== 'pregnancy'}
			<p class="muted">{t('insights.emptyCards', undefined, locale)}</p>
		{/if}
		{#if tracking.synced}<small class="muted">{t('home.lastSynced')}</small>{/if}
	{/if}
</section>

<style>
	.home { display: flex; flex-direction: column; gap: 15px; }
	header, .section-title, .month, .mode { display: flex; align-items: center; }
	header { margin-inline-end: -9px; }
	h1 { margin-inline-end: auto; display: flex; }
	.month, .mode { min-height: 44px; gap: 8px; padding-inline: 10px; font-weight: 540; }
	.mode { margin: -4px auto -10px; border-radius: 32px; color: var(--accent); font-size: .96rem; }
	.period { min-height: 54px; margin: -4px 0 0; }
	.check-in { min-height: 46px; display: flex; align-items: center; justify-content: center; gap: 7px; font-weight: 570; color: var(--accent); margin-block: -9px; }
	p, .home > small { text-align: start; font-size: .94rem; }
	.section-title { justify-content: space-between; margin-bottom: -8px; }
	.section-title h2 { font-size: 1.65rem; }
	.summaries { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
	.summary { border-radius: 22px; padding: 16px; background: var(--blush); text-align: start; }
	.summary { display: flex; flex-direction: column; gap: 5px; }
	.summary span { font-size: .9rem; margin-top: 10px; }
	.summary strong { line-height: 1.13; font-size: 1.2rem; letter-spacing: -.02em; }
	.summary small { margin-top: auto; }
	.phase { background: var(--ice); }

</style>
