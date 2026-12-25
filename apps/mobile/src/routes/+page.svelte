<!-- App shell (Epics 2.6, 3.5, 3.6): launch state, sign-in, onboarding, or tracking tabs. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError, type LockStatus, type Me } from '#shared/api/core.ts';
	import { applyDocumentLocale } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import PartnerHome from '#features/partner-sharing/PartnerHome.svelte';
	import type { Profile, ShareGrant } from '#entities/tracking/types.ts';
	import Onboarding, { type OnboardingResult } from '#widgets/onboarding/Onboarding.svelte';
	import SignIn from '#features/sign-in/SignIn.svelte';
	import TrackingTabs from './TrackingTabs.svelte';
	import { useBack } from './back.svelte.ts';
	import LockScreen from '#features/app-lock/LockScreen.svelte';
	import UpdateSheet from '#features/updater/UpdateSheet.svelte';
	import { updater } from '#features/updater/updater.svelte.ts';

	type View = 'loading' | 'locked' | 'signin' | 'onboarding' | 'home' | 'partner';
	let view = $state<View>('loading');
	let setupStarted = $state(false);
	let returning = $state(false);
	let partnerHome = $state<PartnerHome>();
	let partner = $state(false);
	let invite = $state('');
	let received = $state<ShareGrant[]>([]);
	let inviteGeneration = $state(0);
	let partnerControl = $state<{ ownerId: string; name: string | null; fromPartnerHome: boolean } | null>(null);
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
		if (view === 'partner') return partnerHome;
	});

	trackingStore.setSignedOutHandler(signedOut);

	function signedOut() {
		partner = false;
		partnerControl = null;
		invite = '';
		received = [];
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
		void updater.check({ manual: false });
	}

	function joinPartner(token = '') {
		partner = true;
		invite = token;
		inviteGeneration++;
		pendingOnboarding = null;
		view = signedIn ? 'partner' : 'signin';
	}

	async function openInvite() {
		if (document.hidden || !['home', 'signin', 'onboarding', 'partner'].includes(view)) return;
		const token = await core.takePartnerInvite();
		if (token && view !== 'locked') joinPartner(token);
	}

	async function enterPartnerControl(ownerId: string, name: string | null, fromPartnerHome: boolean) {
		error = null;
		view = 'loading';
		try {
			await core.setPartnerControl(ownerId);
			partnerControl = { ownerId, name, fromPartnerHome };
			trackingStore.reset();
			trackingStore.partnerMode = true;
			view = 'home';
			await trackingStore.loadCache();
			void loadMe();
		} catch (e) {
			error = errorText(e);
			partnerControl = null;
			trackingStore.partnerMode = false;
			view = fromPartnerHome ? 'partner' : 'home';
		}
	}

	async function exitPartnerControl() {
		const returnToPartner = partnerControl?.fromPartnerHome ?? false;
		partnerControl = null;
		await core.setPartnerControl(null);
		trackingStore.reset();
		if (returnToPartner) {
			view = 'partner';
			return;
		}
		await enterHome();
	}

	async function exitPartner() {
		partner = false;
		invite = '';
		received = [];
		view = 'loading';
		try {
			await core.sync();
			const state = await core.launchState();
			if (state.hasData || state.lifeStage) return enterHome();
		} catch (e) { error = errorText(e); }
		setupStarted = true;
		view = 'onboarding';
	}

	async function restorePartner() {
		try {
			received = (await core.listShares()).received;
			if (!received.length) return false;
			joinPartner();
			return true;
		} catch (e) {
			if (isCoreError(e) && e.kind === 'signed_out') {
				signedOut();
				return true;
			}
			return false;
		}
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
				return;
			}
			const token = await core.takePartnerInvite();
			if (token || partner) return joinPartner(token || invite);
			if (!launch.lifeStage && !launch.hasData && !pendingOnboarding) {
				if (signedIn && await restorePartner()) return;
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
		partner = false;
		invite = '';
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
		const guestProfile = guest && trackingStore.data?.me?.id === 'guest'
			? trackingStore.data.me.profile : undefined;
		pendingGuestProfile = guestProfile && hasGuestDetails(guestProfile) ? guestProfile : null;
		guest = false;
		signedIn = true;
		if (partner) {
			view = 'partner';
			return;
		}
		const pending = pendingOnboarding;
		pendingOnboarding = null;
		view = 'loading';
		error = null;
		try {
			await core.sync();
		} catch (e) {
			error = errorText(e);
			if (isCoreError(e) && e.kind === 'offline') {
				trackingStore.offline = true;
			}
			await enterHome();
			return;
		}
		try {
			const launch = await core.launchState();
			if (!launch.lifeStage && !launch.hasData) {
				if (!pending && await restorePartner()) return;
				if (pending) {
					await core.setLifeStage(pending.stage);
					if (pending.lastStart !== null || pending.typicalLength !== null) {
						await trackingStore.saveCycleBasics(pending.lastStart, pending.typicalLength);
					}
					await enterHome();
					return;
				}
				setupStarted = true;
				view = 'onboarding';
				return;
			}
		} catch (e) {
			error = errorText(e);
		}
		await enterHome();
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
				if (lockStatus?.enabled && hiddenAt !== null && (view === 'home' || view === 'partner')) {
					const elapsedSecs = (Date.now() - hiddenAt) / 1000;
					if (elapsedSecs >= lockStatus.timeoutSecs) {
						hiddenAt = null;
						view = 'locked';
						void core.lockApp();
						return;
					}
				}
				hiddenAt = null;
				void openInvite();
				if (view === 'home') {
					void trackingStore.syncNow();
					void updater.check({ manual: false });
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
		window.addEventListener('cyqle-invite', openInvite);
		return () => {
			document.removeEventListener('visibilitychange', onForeground);
			window.removeEventListener('online', onOnline);
			window.removeEventListener('cyqle-invite', openInvite);
		};
	});
</script>

{#if setupStarted && (view === 'onboarding' || view === 'signin')}
	<div hidden={view !== 'onboarding'} class:restore={returning} onanimationend={() => (returning = false)}>
		<Onboarding bind:this={onboarding} onPartner={() => joinPartner()} {signedIn} onDone={handleOnboardingDone} onSignIn={() => (view = 'signin')} />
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
{:else if view === 'partner'}
	{#key inviteGeneration}
		<PartnerHome bind:this={partnerHome} {invite} initial={received} onAccepted={() => (invite = '')}
			onOpenFullControl={(ownerId, name) => void enterPartnerControl(ownerId, name, true)}
			onExit={exitPartner} onSignOut={signOut} onExpired={signedOut}/>
	{/key}
{:else if view === 'signin'}
	<SignIn {partner}
		bind:this={signIn}
		fromOnboarding={pendingOnboarding !== null}
		onSignedIn={handleSignedIn}
		onSkip={!partner && !signedIn && !guest && (!setupStarted || pendingOnboarding) ? handleSkipSignIn : undefined}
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
			partnerControlName={partnerControl ? partnerControl.name : null}
			onOpenFullControl={(ownerId, name) => void enterPartnerControl(ownerId, name, false)}
			onExitPartnerControl={partnerControl ? () => void exitPartnerControl() : undefined}
		/>
	</div>
{/if}

<UpdateSheet locale={trackingStore.data?.me?.locale ?? me?.locale ?? 'en'} />

<style>
	@media (prefers-reduced-motion: no-preference) {
		.restore { animation: restore var(--slide); }
		.restore :global(.question.arrive) { animation: none; }
		@keyframes restore { from { transform: translateX(-20%); opacity: 0; } }
	}
</style>
