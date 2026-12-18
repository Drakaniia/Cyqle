<!-- App shell (Epics 2.6, 3.5, 3.6): launch state, sign-in, onboarding, or tracking tabs. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError, type Me } from '#shared/api/core.ts';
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

	type View = 'loading' | 'signin' | 'onboarding' | 'home';
	let view = $state<View>('loading');
	let tab = $state<Tab>('home');
	let logDate = $state<string>(formatIso(new Date()));
	let settingsOpen = $state(false);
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
			const launch = await core.launchState();
			if (!launch.signedIn) {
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

	onMount(() => {
		void load();

		const onForeground = () => {
			if (view === 'home' && document.visibilityState === 'visible') {
				void trackingStore.syncNow();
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
{:else if view === 'signin'}
	<SignIn onSignedIn={load} />
{:else if view === 'onboarding'}
	<Onboarding onDone={enterHome} />
{:else}
	<main class="screen with-nav">
		<OfflineBanner
			offline={trackingStore.offline}
			syncing={trackingStore.syncing}
			onRetry={() => trackingStore.syncNow()}
		/>
		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}

		{#if tab === 'home'}
			<HomeScreen
				{me}
				onOpenLog={openLog}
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
	<BottomNav active={tab} onSelect={(next) => (tab = next)} />
{/if}

<style>
	.with-nav {
		padding-bottom: calc(88px + env(safe-area-inset-bottom, 0px));
	}
</style>
