<!-- App shell (Epics 2.6, 3.5, 3.6): launch state, sign-in, onboarding, or tracking tabs. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError, type LockStatus, type Me } from '#shared/api/core.ts';
	import { applyDocumentLocale } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Profile } from '#entities/tracking/types.ts';
	import Onboarding, { type OnboardingResult } from '#widgets/onboarding/Onboarding.svelte';
	import SignIn from '#features/sign-in/SignIn.svelte';
	import TrackingTabs from './TrackingTabs.svelte';
	import { useBack } from './back.svelte.ts';
	import LockScreen from '#features/app-lock/LockScreen.svelte';

	type View = 'loading' | 'locked' | 'signin' | 'onboarding' | 'home';
	let view = $state<View>('loading');
	let setupStarted = $state(false);
	let returning = $state(false);
	let onboarding = $state<Onboarding>();
	let signIn = $state<SignIn>();
	let tracking = $state<TrackingTabs>();
	let lockStatus = $state<LockStatus | null>(null);
	let hiddenAt = $state<number | null>(null);
	let me = $state<Me | null>(null);
	let signedIn = $state(false);
	let guest = $state(false);
	let pendingOnboarding = $state<OnboardingResult | null>(null);
	let pendingGuestProfile = $state<Profile | null>(null);
	let error = $state<string | null>(null);

	useBack(() => {
		if (view === 'onboarding') return onboarding;
		if (view === 'signin') return signIn;
		if (view === 'home') return tracking;
	});

	trackingStore.setSignedOutHandler(signedOut);

	function signedOut() {
		signedIn = false;
		guest = false;
		pendingOnboarding = null;
		pendingGuestProfile = null;
		me = null;
		trackingStore.reset();
		view = 'signin';
	}

	async function enterHome() {
		setupStarted = false;
		returning = false;
		view = 'home';
		await trackingStore.loadCache();
		if (typeof performance !== 'undefined') {
			performance.mark('cyqle:home-ready');
		}
		void trackingStore.syncNow();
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

	function returnFromSignIn() {
		returning = true;
		if (guest) {
			view = 'home';
		} else {
			pendingOnboarding = null;
			setupStarted = true;
			view = 'onboarding';
		}
	}

	function hasGuestDetails(profile?: Profile): boolean {
		return Boolean(
			profile &&
				(profile.display_name ||
					profile.birth_date ||
					profile.photo ||
					profile.avatar !== 'lavender')
		);
	}

	async function handleSignedIn() {
		const guestProfile = guest ? trackingStore.data?.me?.profile : undefined;
		if (hasGuestDetails(guestProfile)) {
			pendingGuestProfile = guestProfile!;
		}
		signedIn = true;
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
				signedOut();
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
			signedOut();
		} catch (e) {
			error = errorText(e);
		}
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
	<div hidden={view !== 'onboarding'} class:restore={returning} onanimationend={() => (returning = false)}>
		<Onboarding bind:this={onboarding} {signedIn} onDone={handleOnboardingDone} onSignIn={() => (view = 'signin')} />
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
		bind:this={signIn}
		fromOnboarding={pendingOnboarding !== null}
		onSignedIn={handleSignedIn}
		onSkip={!signedIn && !guest && (!setupStarted || pendingOnboarding) ? handleSkipSignIn : undefined}
		backLabel={guest ? 'Back to profile' : 'Back to setup'}
		onBack={guest || !signedIn ? returnFromSignIn : undefined}
	/>
{/if}

{#if view === 'home' || (guest && view === 'signin')}
	<div hidden={view !== 'home'} class:restore={returning} onanimationend={() => (returning = false)}>
		<TrackingTabs
			bind:this={tracking}
			{me}
			{signedIn}
			{pendingGuestProfile}
			{error}
			onSignIn={() => (view = 'signin')}
			onSignOut={signOut}
			onSaved={() => void loadMe()}
			onTransferDone={() => (pendingGuestProfile = null)}
			onLockChanged={(next) => (lockStatus = next)}
			onAccountDeleted={() => {
				lockStatus = null;
				signedOut();
			}}
		/>
	</div>
{/if}

<style>
	@media (prefers-reduced-motion: no-preference) {
		.restore { animation: restore var(--slide); }
		.restore :global(.question.arrive) { animation: none; }
		@keyframes restore { from { transform: translateX(-20%); opacity: 0; } }
	}
</style>
