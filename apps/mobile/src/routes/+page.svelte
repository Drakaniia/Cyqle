<!-- App shell (Epics 2.6, 3.5, 3.6): launch state, sign-in, onboarding, or tracking tabs. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError, type LockStatus, type Me } from '#shared/api/core.ts';
	import { applyDocumentLocale } from '#shared/i18n/index.ts';
	import { formatIso } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import Onboarding from '#lib/Onboarding.svelte';
	import SignIn from '#lib/SignIn.svelte';
	import OfflineBanner from '#widgets/offline-banner/OfflineBanner.svelte';
	import BottomNav, { type Tab } from '#widgets/bottom-nav/BottomNav.svelte';
	import HomeScreen from '#widgets/home-overview/HomeScreen.svelte';
	import CalendarScreen from '#widgets/calendar-month/CalendarScreen.svelte';
	import InsightsScreen from '#widgets/insights-dashboard/InsightsScreen.svelte';
	import DayLogSheet from '#features/day-log/DayLogSheet.svelte';
	import FertilitySettingsSheet from '#features/fertility-settings/FertilitySettingsSheet.svelte';
	import LifeStageSheet from '#features/life-stage/LifeStageSheet.svelte';
	import RemindersSheet from '#features/reminders/RemindersSheet.svelte';
	import SharingSheet from '#features/partner-sharing/SharingSheet.svelte';
	import PrivacySheet from '#features/privacy/PrivacySheet.svelte';
	import LockScreen from '#features/app-lock/LockScreen.svelte';

	type View = 'loading' | 'locked' | 'signin' | 'onboarding' | 'home';
	let view = $state<View>('loading');
	let tab = $state<Tab>('home');
	let logDate = $state<string>(formatIso(new Date()));
	let settingsOpen = $state(false);
	let modeOpen = $state(false);
	let remindersOpen = $state(false);
	let sharingOpen = $state(false);
	let privacyOpen = $state(false);
	let lockStatus = $state<LockStatus | null>(null);
	let hiddenAt = $state<number | null>(null);
	let me = $state<Me | null>(null);
	let error = $state<string | null>(null);

	trackingStore.setSignedOutHandler(() => {
		me = null;
		trackingStore.reset();
		view = 'signin';
	});

	async function enterHome() {
		view = 'home';
		await trackingStore.loadCache();
		if (typeof performance !== 'undefined') {
			performance.mark('cyqle:home-ready');
		}
		if (trackingStore.data?.today) {
			logDate = trackingStore.data.today;
		}
		void trackingStore.syncNow().then(() => {
			if (trackingStore.data?.today) {
				logDate = trackingStore.data.today;
			}
		});
		void loadMe();
	}

	async function load() {
		error = null;
		try {
			lockStatus = await core.getLockStatus();
			const launch = await core.launchState();
			if (launch.locked) {
				view = 'locked';
			} else if (!launch.signedIn) {
				view = 'signin';
			} else if (!launch.lifeStage) {
				view = 'onboarding';
			} else {
				await enterHome();
			}
		} catch (e) {
			error = errorText(e);
			view = 'signin';
		}
	}

	async function loadMe() {
		try {
			me = await core.getMe();
		} catch (e) {
			if (isCoreError(e) && e.kind === 'signed_out') {
				me = null;
				trackingStore.reset();
				view = 'signin';
			} else if (isCoreError(e) && e.kind === 'offline') {
				trackingStore.offline = true;
			} else {
				error = errorText(e);
			}
		}
	}

	async function signOut() {
		try {
			await core.signOut();
			me = null;
			trackingStore.reset();
			view = 'signin';
		} catch (e) {
			error = errorText(e);
		}
	}

	function openLog(date: string) {
		logDate = date;
		tab = 'log';
	}

	$effect(() => {
		applyDocumentLocale(trackingStore.data?.me?.locale ?? me?.locale ?? 'en');
	});

	onMount(() => {
		void load();

		const onForeground = () => {
			if (document.visibilityState === 'hidden') {
				hiddenAt = Date.now();
				return;
			}
			if (document.visibilityState === 'visible') {
				if (lockStatus?.enabled && hiddenAt !== null && view === 'home') {
					const elapsedSecs = (Date.now() - hiddenAt) / 1000;
					if (elapsedSecs >= lockStatus.timeoutSecs) {
						hiddenAt = null;
						void core.lockApp().then(() => {
							view = 'locked';
						});
						return;
					}
				}
				hiddenAt = null;
				if (view === 'home') {
					void trackingStore.syncNow();
				}
			}
		};
		const onOnline = () => {
			if (view === 'home') {
				void trackingStore.syncNow();
			}
		};

		document.addEventListener('visibilitychange', onForeground);
		window.addEventListener('online', onOnline);
		return () => {
			document.removeEventListener('visibilitychange', onForeground);
			window.removeEventListener('online', onOnline);
		};
	});
</script>

{#if view === 'loading'}
	<main class="screen" aria-busy="true"></main>
{:else if view === 'locked'}
	<LockScreen
		biometricEnabled={lockStatus?.biometricEnabled ?? false}
		biometricAvailable={lockStatus?.biometricAvailable ?? false}
		onUnlocked={load}
	/>
{:else if view === 'signin'}
	<SignIn onSignedIn={load} />
{:else if view === 'onboarding'}
	<Onboarding onDone={enterHome} />
{:else}
	<main class="screen with-nav">
		<OfflineBanner
			offline={trackingStore.offline}
			syncing={trackingStore.syncing}
			lastSyncedAt={trackingStore.data?.last_synced_at ?? null}
			locale={me?.locale ?? 'en'}
			onRetry={() => trackingStore.syncNow()}
		/>
		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}

		{#if tab === 'home'}
			<HomeScreen
				{me}
				onOpenLog={openLog}
				onOpenMode={() => (modeOpen = true)}
				onOpenReminders={() => (remindersOpen = true)}
				onOpenSharing={() => (sharingOpen = true)}
				onOpenPrivacy={() => (privacyOpen = true)}
				onOpenSettings={() => (settingsOpen = true)}
				onSignOut={signOut}
			/>
		{:else if tab === 'calendar'}
			<CalendarScreen locale={me?.locale ?? 'en'} onOpenLog={openLog} />
		{:else if tab === 'insights'}
			<InsightsScreen {me} onOpenSettings={() => (settingsOpen = true)} />
		{:else}
			<DayLogSheet
				date={logDate}
				locale={me?.locale ?? 'en'}
				onDateChange={(next) => (logDate = next)}
			/>
		{/if}
	</main>
	<FertilitySettingsSheet
		open={settingsOpen}
		me={trackingStore.data?.me ?? me}
		locale={me?.locale ?? 'en'}
		onClose={() => (settingsOpen = false)}
		onSaved={() => void loadMe()}
	/>
	<LifeStageSheet
		open={modeOpen}
		currentMode={trackingStore.data?.current_mode ?? 'period'}
		activePregnancy={trackingStore.data?.active_pregnancy ?? null}
		history={trackingStore.data?.life_stages ?? []}
		today={trackingStore.data?.today ?? logDate}
		lastPeriodStart={trackingStore.data?.cycles.at(-1)?.start ?? null}
		locale={me?.locale ?? 'en'}
		onClose={() => (modeOpen = false)}
	/>
	<RemindersSheet
		open={remindersOpen}
		today={trackingStore.data?.today ?? logDate}
		locale={me?.locale ?? 'en'}
		onClose={() => (remindersOpen = false)}
	/>
	<SharingSheet
		open={sharingOpen}
		locale={me?.locale ?? 'en'}
		onClose={() => (sharingOpen = false)}
	/>
	<PrivacySheet
		open={privacyOpen}
		onClose={() => (privacyOpen = false)}
		onLockChanged={(next) => (lockStatus = next)}
		onAccountDeleted={() => {
			privacyOpen = false;
			me = null;
			lockStatus = null;
			trackingStore.reset();
			view = 'signin';
		}}
	/>
	<BottomNav active={tab} onSelect={(next) => (tab = next)} />
{/if}

<style>
	.with-nav {
		padding-bottom: calc(88px + env(safe-area-inset-bottom, 0px));
	}
</style>
