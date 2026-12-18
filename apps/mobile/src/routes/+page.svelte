<!-- App shell (roadmap Epic 2.6): launch state, then sign-in, onboarding, or home. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText, isCoreError, type Me } from '#lib/core.ts';
	import Onboarding from '#lib/Onboarding.svelte';
	import SignIn from '#lib/SignIn.svelte';

	type View = 'loading' | 'signin' | 'onboarding' | 'home';
	let view = $state<View>('loading');
	let me = $state<Me | null>(null);
	let error = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		error = null;
		try {
			const launch = await core.launchState();
			view = !launch.signedIn ? 'signin' : launch.lifeStage ? 'home' : 'onboarding';
			if (view === 'home') await loadMe();
		} catch (e) {
			error = errorText(e);
			view = 'signin';
		}
	}

	async function loadMe() {
		try {
			me = await core.getMe();
		} catch (e) {
			if (isCoreError(e) && e.kind === 'signed_out') view = 'signin';
			error = errorText(e);
		}
	}

	async function signOut() {
		busy = true;
		try {
			await core.signOut();
			me = null;
			view = 'signin';
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}

	onMount(load);
</script>

{#if view === 'loading'}
	<main class="screen" aria-busy="true"></main>
{:else if view === 'signin'}
	<SignIn onSignedIn={load} />
{:else if view === 'onboarding'}
	<Onboarding
		onDone={() => {
			view = 'home';
			loadMe();
		}}
	/>
{:else}
	<main class="screen">
		<h1>Cyqle</h1>
		<p class="muted">Your cycle will show here once tracking arrives.</p>
		{#if me}
			<p class="muted">Signed in · {me.timezone}</p>
		{/if}
		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}
		<div class="spacer"></div>
		<button class="btn" disabled={busy} onclick={signOut}>Sign out</button>
	</main>
{/if}
