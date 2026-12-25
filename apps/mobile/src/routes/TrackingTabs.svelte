<script lang="ts">
	import type { LockStatus, Me } from '#shared/api/core.ts';
	import { formatIso } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import OfflineBanner from '#widgets/offline-banner/OfflineBanner.svelte';
	import BottomNav from '#widgets/bottom-nav/BottomNav.svelte';
	import type { Tab } from '#widgets/bottom-nav/tabs.ts';
	import ProfileScreen from '#widgets/profile/ProfileScreen.svelte';
	import HomeScreen from '#widgets/home-overview/HomeScreen.svelte';
	import CalendarScreen from '#widgets/calendar-month/CalendarScreen.svelte';
	import InsightsScreen from '#widgets/insights-dashboard/InsightsScreen.svelte';
	import DayLogSheet from '#features/day-log/DayLogSheet.svelte';
	import FertilitySettingsSheet from '#features/fertility-settings/FertilitySettingsSheet.svelte';
	import LifeStageSheet from '#features/life-stage/LifeStageSheet.svelte';
	import RemindersSheet from '#features/reminders/RemindersSheet.svelte';
	import SharingSheet from '#features/partner-sharing/SharingSheet.svelte';
	import PrivacySheet from '#features/privacy/PrivacySheet.svelte';
	import TabPager from './TabPager.svelte';

	let { me, signedIn, error, onSignIn, onSignOut, onSaved, onLockChanged, onAccountDeleted }: {
		me: Me | null;
		signedIn: boolean;
		error: string | null;
		onSignIn: () => void;
		onSignOut: () => void;
		onSaved: () => void;
		onLockChanged: (next: LockStatus) => void;
		onAccountDeleted: () => void;
	} = $props();

	type Sheet = 'mode' | 'settings' | 'reminders' | 'sharing' | 'privacy';
	let sheet = $state<Sheet | null>(null);
	let sharing = $state<SharingSheet>();
	let log = $state<DayLogSheet>();
	let pager: TabPager;
	let visits = $state<Tab[]>(['home']);
	const active = $derived(visits[visits.length - 1]);
	const locale = $derived(me?.locale ?? 'en');
	const today = $derived(trackingStore.data?.today ?? formatIso(new Date()));
	let calendarTarget = $state<{ date: string } | null>(null);
	let logDate = $state<string | null>(null);

	export function canGoBack() {
		return sheet !== null || visits.length > 1;
	}

	export function back() {
		if (sheet === 'sharing' && sharing?.backToList()) return;
		if (sheet) closeSheet();
		else if (visits.length > 1) visits.pop();
	}

	function closeSheet() {
		sheet = null;
	}

	function navigate(next: Tab, date?: string) {
		if (active === next) return;
		if (date) {
			if (next === 'calendar') calendarTarget = { date };
			if (next === 'log') {
				if (log) log.changeDate(date);
				else logDate = date;
			}
			pager.scrollToTop(next);
		}
		visits.push(next);
	}

	function openLog(date: string) {
		navigate('log', date);
	}
</script>

<TabPager bind:this={pager} {active} onSelect={navigate}>
	{#snippet children(tab)}
		<OfflineBanner
			offline={trackingStore.offline}
			syncing={trackingStore.syncing}
			lastSyncedAt={trackingStore.data?.last_synced_at ?? null}
			{locale}
			onRetry={() => trackingStore.syncNow()}
		/>
		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}

		{#if tab === 'home'}
			<HomeScreen
				{me}
				onOpenLog={openLog}
				onCalendar={(date) => navigate('calendar', date)}
				onInsights={() => navigate('insights')}
				onOpenMode={() => (sheet = 'mode')}
				onOpenReminders={() => (sheet = 'reminders')}
			/>
		{:else if tab === 'profile'}
			<ProfileScreen
				{signedIn}
				onOpenMode={() => (sheet = 'mode')}
				onOpenReminders={() => (sheet = 'reminders')}
				onOpenSharing={() => (sheet = 'sharing')}
				onOpenPrivacy={() => (sheet = 'privacy')}
				onOpenSettings={() => (sheet = 'settings')}
				{onSignIn}
				{onSignOut}
			/>
		{:else if tab === 'calendar'}
			<CalendarScreen target={calendarTarget} active={active === tab} {locale} onOpenLog={openLog} />
		{:else if tab === 'insights'}
			<InsightsScreen {me} onOpenSettings={() => (sheet = 'settings')} />
		{:else}
			<DayLogSheet
				bind:this={log}
				date={logDate ?? today}
				active={active === tab}
				{locale}
				onDateChange={(next) => (logDate = next)}
			/>
		{/if}
	{/snippet}
</TabPager>

<FertilitySettingsSheet
	open={sheet === 'settings'}
	me={trackingStore.data?.me ?? me}
	{locale}
	onClose={closeSheet}
	{onSaved}
/>
<LifeStageSheet
	open={sheet === 'mode'}
	currentMode={trackingStore.data?.current_mode ?? 'period'}
	activePregnancy={trackingStore.data?.active_pregnancy ?? null}
	history={trackingStore.data?.life_stages ?? []}
	{today}
	lastPeriodStart={trackingStore.data?.cycles.at(-1)?.start ?? null}
	{locale}
	onClose={closeSheet}
/>
<RemindersSheet open={sheet === 'reminders'} {today} {locale} onClose={closeSheet} />
<SharingSheet bind:this={sharing} open={sheet === 'sharing'} {locale} onClose={closeSheet} />
<PrivacySheet open={sheet === 'privacy'} onClose={closeSheet} {onLockChanged} {onAccountDeleted} />
<BottomNav {active} onSelect={navigate} />
