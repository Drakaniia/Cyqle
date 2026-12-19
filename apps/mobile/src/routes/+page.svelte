<!-- App shell (Epics 2.6, 3.5, 3.6): launch state, sign-in, onboarding, or tracking tabs. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError, type LockStatus, type Me } from '#shared/api/core.ts';
	import { applyDocumentLocale } from '#shared/i18n/index.ts';
	import { formatIso } from '#shared/lib/dates.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import Onboarding, { type OnboardingResult } from '#widgets/onboarding/Onboarding.svelte';
	import SignIn from '#features/sign-in/SignIn.svelte';
	import OfflineBanner from '#widgets/offline-banner/OfflineBanner.svelte';
	import BottomNav, { type Tab } from '#widgets/bottom-nav/BottomNav.svelte';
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
	import LockScreen from '#features/app-lock/LockScreen.svelte';

	type View = 'loading' | 'locked' | 'signin' | 'onboarding' | 'home';
	let view = $state<View>('loading');
	let tab = $state<Tab>('home');
	let calendarDate = $state<string | null>(null);
	let setupStarted = $state(false);
	let logDate = $state<string>(formatIso(new Date()));
	let settingsOpen = $state(false);
	let modeOpen = $state(false);
	let remindersOpen = $state(false);
	let sharingOpen = $state(false);
	let privacyOpen = $state(false);
	let lockStatus = $state<LockStatus | null>(null);
	let hiddenAt = $state<number | null>(null);
	let me = $state<Me | null>(null);
	let signedIn = $state(false);
	let guest = $state(false);
	let pendingOnboarding = $state<OnboardingResult | null>(null);
	let error = $state<string | null>(null);

	trackingStore.setSignedOutHandler(() => {
		signedIn = false;
		guest = false;
		pendingOnboarding = null;
		me = null;
		trackingStore.reset();
		view = 'signin';
	});

	async function enterHome() {
		setupStarted = false;
		navigate('home');
		view = 'home';
		await trackingStore.loadCache();
		if (typeof performance !== 'undefined') {
			performance.mark('cyqle:home-ready');
		}
		if (tab !== 'log' && trackingStore.data?.today) {
			logDate = trackingStore.data.today;
		}
		void trackingStore.syncNow().then(() => {
			if (tab !== 'log' && trackingStore.data?.today) {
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
			signedIn = launch.signedIn;
			guest = launch.guest;
			if (launch.locked) {
				view = 'locked';
			} else if (!launch.lifeStage && !pendingOnboarding) {
				view = 'onboarding';
				setupStarted = true;
			} else if (!launch.signedIn && !launch.guest) {
				view = 'signin';
			} else {
				await enterHome();
			}
		} catch (e) {
			error = errorText(e);
			view = 'signin';
		}
	}

	async function handleOnboardingDone(result: OnboardingResult) {
		if (signedIn) {
			await enterHome();
			return;
		}
		pendingOnboarding = result;
		view = 'signin';
	}

	async function handleSignedIn() {
		signedIn = true;
		guest = false;
		if (pendingOnboarding) {
			const pending = pendingOnboarding;
			pendingOnboarding = null;
			await core.setLifeStage(pending.stage);
			if (pending.lastStart !== null || pending.typicalLength !== null) {
				await trackingStore.saveCycleBasics(pending.lastStart, pending.typicalLength);
			}
		}
		await load();
	}

	async function handleSkipSignIn() {
		await core.enterGuestMode();
		guest = true;
		if (pendingOnboarding) {
			const pending = pendingOnboarding;
			pendingOnboarding = null;
			await core.setLifeStage(pending.stage);
			if (pending.lastStart !== null || pending.typicalLength !== null) {
				await trackingStore.saveCycleBasics(pending.lastStart, pending.typicalLength);
			}
		}
		await enterHome();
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
			signedIn = false;
			pendingOnboarding = null;
			me = null;
			trackingStore.reset();
			view = 'signin';
		} catch (e) {
			error = errorText(e);
		}
	}

	function navigate(next: Tab, date?: string) {
		if (next === 'log' && tab === 'log' && !date) return;
		if (next === 'log') logDate = date ?? trackingStore.data?.today ?? formatIso(new Date());
		if (next === 'calendar') calendarDate = date ?? null;
		tab = next;
		window.scrollTo(0, 0);
	}

	function openLog(date: string) {
		navigate('log', date);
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

{#if setupStarted && (view === 'onboarding' || view === 'signin')}
	<div hidden={view !== 'onboarding'}>
		<Onboarding {signedIn} onDone={handleOnboardingDone} onSignIn={() => (view = 'signin')} />
	</div>
{/if}

{#if view === 'loading'}
	<main class="screen" aria-busy="true"><p class="sr-only">Loading…</p></main>
{:else if view === 'locked'}
	<LockScreen
		biometricEnabled={lockStatus?.biometricEnabled ?? false}
		biometricAvailable={lockStatus?.biometricAvailable ?? false}
		onUnlocked={load}
	/>
{:else if view === 'signin'}
	<SignIn
		fromOnboarding={pendingOnboarding !== null}
		onSignedIn={handleSignedIn}
		onSkip={!signedIn && !guest && (!setupStarted || pendingOnboarding) ? handleSkipSignIn : undefined}
		backLabel={guest ? 'Back to profile' : 'Back to setup'}
		onBack={guest
			? () => (view = 'home')
			: !signedIn
				? () => {
						pendingOnboarding = null;
						setupStarted = true;
						view = 'onboarding';
					}
				: undefined}
	/>
{:else if view === 'home'}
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
				onCalendar={(date) => navigate('calendar', date)}
				onInsights={() => navigate('insights')}
				onOpenMode={() => (modeOpen = true)}
				onOpenReminders={() => (remindersOpen = true)}
			/>
		{:else if tab === 'profile'}
			<ProfileScreen
				{signedIn}
				onOpenMode={() => (modeOpen = true)}
				onOpenReminders={() => (remindersOpen = true)}
				onOpenSharing={() => (sharingOpen = true)}
				onOpenPrivacy={() => (privacyOpen = true)}
				onOpenSettings={() => (settingsOpen = true)}
				onSignIn={() => (view = 'signin')}
				onSignOut={signOut}
			/>
		{:else if tab === 'calendar'}
			<CalendarScreen initialDate={calendarDate} locale={me?.locale ?? 'en'} onOpenLog={openLog} />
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
			signedIn = false;
			pendingOnboarding = null;
			me = null;
			lockStatus = null;
			trackingStore.reset();
			view = 'signin';
		}}
	/>
	<BottomNav active={tab} onSelect={navigate} />
{/if}

<style>
	.with-nav {
		padding-bottom: calc(var(--nav-height) + 18px);
	}
</style>
