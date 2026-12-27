<script lang="ts">
	import type { LockStatus, Me } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import { formatIso } from '#shared/lib/dates.ts';
	import Sheet from '#shared/ui/Sheet.svelte';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Profile } from '#entities/tracking/types.ts';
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
	import PartnerBanner from '#features/partner-sharing/PartnerBanner.svelte';
	import PrivacySheet from '#features/privacy/PrivacySheet.svelte';
	import BackupSheet from '#features/backup/BackupSheet.svelte';
	import EditProfileSheet from '#features/profile-settings/EditProfileSheet.svelte';
	import RegionSheet from '#features/profile-settings/RegionSheet.svelte';
	import TransferProfileSheet from '#features/profile-settings/TransferProfileSheet.svelte';
	import TabPager from './TabPager.svelte';

	let {
		me,
		signedIn,
		pendingGuestProfile = null,
		error,
		onSignIn,
		onSignOut,
		onSaved,
		onTransferDone,
		onLockChanged,
		onAccountDeleted,
		partnerControlName = null,
		onOpenFullControl,
		onExitPartnerControl
	}: {
		me: Me | null;
		signedIn: boolean;
		pendingGuestProfile?: Profile | null;
		error: string | null;
		onSignIn: () => void;
		onSignOut: () => void;
		onSaved: () => void;
		onTransferDone: () => void;
		onLockChanged: (next: LockStatus) => void;
		onAccountDeleted: () => void;
		partnerControlName?: string | null;
		onOpenFullControl?: (ownerId: string, name: string | null) => void;
		onExitPartnerControl?: () => void;
	} = $props();

	type ActiveSheet = 'edit' | 'mode' | 'settings' | 'region' | 'reminders' | 'sharing' | 'privacy' | 'backup';
	let sheet = $state<ActiveSheet | null>(null);
	let sharing = $state<SharingSheet>();
	let calendar = $state<CalendarScreen>();
	let log = $state<DayLogSheet>();
	let pager: TabPager;
	let visits = $state<Tab[]>(['home']);
	const active = $derived(visits[visits.length - 1]);
	const effectiveMe = $derived(trackingStore.data?.me ?? me);
	const locale = $derived(effectiveMe?.locale ?? 'en');
	const today = $derived(trackingStore.data?.today ?? formatIso(new Date()));
	const showTransfer = $derived(
		Boolean(
			pendingGuestProfile &&
				signedIn &&
				!trackingStore.syncing &&
				effectiveMe &&
				effectiveMe.id !== 'guest' &&
				!sameProfile(pendingGuestProfile, effectiveMe.profile)
		)
	);
	let calendarTarget = $state<{ date: string } | null>(null);
	let logDate = $state<string | null>(null);

	$effect(() => {
		if (
			pendingGuestProfile &&
			signedIn &&
			!trackingStore.syncing &&
			effectiveMe &&
			effectiveMe.id !== 'guest' &&
			sameProfile(pendingGuestProfile, effectiveMe.profile)
		) {
			onTransferDone();
		}
	});

	function sameProfile(a?: Profile, b?: Profile): boolean {
		return (
			(a?.display_name ?? null) === (b?.display_name ?? null) &&
			(a?.birth_date ?? null) === (b?.birth_date ?? null) &&
			(a?.avatar ?? 'lavender') === (b?.avatar ?? 'lavender') &&
			(a?.photo ?? null) === (b?.photo ?? null)
		);
	}

	export function canGoBack() {
		return showTransfer || sheet !== null || Boolean(calendar?.hasDetail()) || visits.length > 1;
	}

	export function back() {
		if (showTransfer) {
			onTransferDone();
			return;
		}
		if (sheet === 'sharing' && sharing?.backToList()) return;
		if (sheet) closeSheet();
		else if (calendar?.closeDetail()) return;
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
			if (next !== 'calendar') pager.scrollToTop(next);
		}
		visits.push(next);
	}

	function openLog(date: string) {
		navigate('log', date);
	}
</script>

<TabPager bind:this={pager} {active} onSelect={navigate}>
	{#snippet children(tab)}
		{#if onExitPartnerControl}
			<PartnerBanner name={partnerControlName} {locale} onExit={onExitPartnerControl} />
		{/if}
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
				me={effectiveMe}
				onOpenLog={openLog}
				onCalendar={(date) => navigate('calendar', date)}
				onInsights={() => navigate('insights')}
				onOpenMode={() => (sheet = 'mode')}
				onOpenReminders={() => (sheet = 'reminders')}
			/>
		{:else if tab === 'profile'}
			<ProfileScreen
				me={effectiveMe}
				{signedIn}
				onOpenEdit={() => (sheet = 'edit')}
				onOpenMode={() => (sheet = 'mode')}
				onOpenReminders={() => (sheet = 'reminders')}
				onOpenRegion={() => (sheet = 'region')}
				onOpenSharing={() => (sheet = 'sharing')}
				onOpenPrivacy={() => (sheet = 'privacy')}
				onOpenBackup={onExitPartnerControl ? undefined : () => (sheet = 'backup')}
				onOpenSettings={() => (sheet = 'settings')}
				{onSignIn}
				{onSignOut}
			/>
		{:else if tab === 'calendar'}
			<CalendarScreen bind:this={calendar} target={calendarTarget} active={active === tab} {locale} onOpenLog={openLog} />
		{:else if tab === 'insights'}
			<InsightsScreen me={effectiveMe} onOpenSettings={() => (sheet = 'settings')} />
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

{#if sheet === 'edit'}
	<EditProfileSheet
		profile={effectiveMe?.profile}
		{today}
		{signedIn}
		{onSaved}
		onClose={closeSheet}
	/>
{/if}
{#if sheet === 'region'}
	<RegionSheet
		me={effectiveMe}
		{today}
		{signedIn}
		{onSaved}
		onClose={closeSheet}
	/>
{/if}
{#if sheet === 'backup' && !onExitPartnerControl}
	<BackupSheet {signedIn} {locale} onClose={closeSheet} {onSaved} />
{/if}
<FertilitySettingsSheet
	open={sheet === 'settings'}
	me={effectiveMe}
	{signedIn}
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
<RemindersSheet {signedIn} open={sheet === 'reminders'} {today} {locale} onClose={closeSheet} />
{#if signedIn && !onExitPartnerControl}
	<SharingSheet
		bind:this={sharing}
		open={sheet === 'sharing'}
		{locale}
		onClose={closeSheet}
		{onOpenFullControl}
	/>
{:else if sheet === 'sharing' && !onExitPartnerControl}
	<Sheet title={t('profile.sharing', undefined, locale)} onClose={closeSheet}>
		<p class="muted">{t('profile.sharingHint', undefined, locale)}</p>
		<button
			type="button"
			class="btn primary"
			onclick={() => {
				closeSheet();
				onSignIn();
			}}
		>
			{t('common.signIn', undefined, locale)}
		</button>
	</Sheet>
{/if}
<PrivacySheet {signedIn} {locale} open={sheet === 'privacy'} onClose={closeSheet} {onLockChanged} {onAccountDeleted} />
{#if showTransfer && pendingGuestProfile}
	<TransferProfileSheet
		guest={pendingGuestProfile}
		account={effectiveMe?.profile}
		{locale}
		{onSaved}
		onClose={onTransferDone}
	/>
{/if}
<BottomNav {active} onSelect={navigate} />
