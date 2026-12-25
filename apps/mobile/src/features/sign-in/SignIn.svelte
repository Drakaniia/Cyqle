<script lang="ts">
	import Mail from '@lucide/svelte/icons/mail';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import Brand from '#shared/ui/Brand.svelte';
	import { core, errorText } from '#shared/api/core.ts';

	let {
		onSignedIn,
		onSkip,
		onBack,
		backLabel = 'Back to setup',
		fromOnboarding = false
	}: {
		onSignedIn: () => Promise<void> | void;
		onSkip?: () => Promise<void> | void;
		onBack?: () => void;
		backLabel?: string;
		fromOnboarding?: boolean;
	} = $props();

	let step = $state<'email' | 'code' | 'password'>('email');
	let authMode = $state<'sign-in' | 'sign-up'>('sign-in');
	let email = $state('');
	let password = $state('');
	let name = $state('');
	let code = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let resendIn = $state(0);
	let previous = $state(false);

	$effect(() => {
		if (step !== 'code' || resendIn <= 0) return;
		const timer = setInterval(() => {
			resendIn = Math.max(0, resendIn - 1);
		}, 1000);
		return () => clearInterval(timer);
	});

	export function canGoBack() {
		return step !== 'email' || !!onBack;
	}

	export function back() {
		if (busy) return;
		if (step === 'email') return onBack?.();
		error = null;
		notice = null;
		resendIn = 0;
		previous = true;
		step = 'email';
	}

	async function run(action: () => Promise<void>) {
		busy = true;
		error = null;
		notice = null;
		try {
			await action();
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}

	const sendCode = () =>
		run(async () => {
			await core.requestCode(email.trim());
			code = '';
			resendIn = 60;
			previous = false;
			step = 'code';
		});

	const resendCode = () =>
		run(async () => {
			await core.requestCode(email.trim());
			code = '';
			resendIn = 60;
			notice = 'New code sent.';
		});

	const verify = () =>
		run(async () => {
			await core.verifyCode(email.trim(), code.trim());
			await onSignedIn();
		});

	const submitPassword = () =>
		run(async () => {
			const addr = email.trim();
			if (authMode === 'sign-up') {
				await core.signUpWithPassword(addr, password, name.trim() || addr.split('@')[0]);
			} else {
				await core.signInWithPassword(addr, password);
			}
			await onSignedIn();
		});

	const google = () =>
		run(async () => {
			await core.signInWithGoogle();
			await onSignedIn();
		});

	const skip = () =>
		run(async () => {
			if (onSkip) {
				await onSkip();
			}
		});
</script>

<main class="screen">
	<Brand />
	<div class="spacer"></div>
	{#key step}
	<div class="auth arrive" style:--travel={previous ? '-26px' : '26px'}>
	{#if step === 'email'}
		<h1>{fromOnboarding ? 'Save your cycle profile' : 'Welcome to Cyqle'}</h1>
		<p class="muted">
			{fromOnboarding
				? 'Sign in to save your setup and keep your cycle data safe across devices.'
				: 'Sign in to keep your cycle data safe across devices.'}
		</p>
		<form
			onsubmit={(e) => {
				e.preventDefault();
				sendCode();
			}}
		>
			<label class="field">
				Email
				<input
					placeholder="you@example.com"
					type="email"
					autocomplete="email"
					autocapitalize="none"
					autocorrect="off"
					enterkeyhint="send"
					required
					bind:value={email}
				/>
			</label>
			<button class="btn primary wide" type="submit" disabled={busy || !email.trim()}>
				<Mail size={19}/> Email me a code
			</button>
		</form>
		<button
			class="btn wide"
			type="button"
			disabled={busy}
			onclick={() => {
				error = null;
				notice = null;
				previous = false;
				step = 'password';
			}}
		>
			Use email &amp; password
		</button>
		<button class="btn wide" type="button" disabled={busy} onclick={google}>
			Continue with Google
		</button>
		{#if onSkip}
			<button class="btn wide" type="button" disabled={busy} onclick={skip}>
				Skip for now
			</button>
		{/if}
		{#if onBack}
			<button class="link" type="button" disabled={busy} onclick={back}>
				<ArrowLeft size={17}/> {backLabel}
			</button>
		{/if}
	{:else if step === 'password'}
		<h1>{authMode === 'sign-up' ? 'Create your account' : 'Sign in with password'}</h1>
		<p class="muted">
			{authMode === 'sign-up'
				? 'Create a Cyqle account to keep your cycle data safe across devices.'
				: 'Enter your email and password to sign in.'}
		</p>
		<form
			onsubmit={(e) => {
				e.preventDefault();
				submitPassword();
			}}
		>
			{#if authMode === 'sign-up'}
				<label class="field">
					Name
					<input
						placeholder="Your name"
						type="text"
						autocomplete="name"
						bind:value={name}
					/>
				</label>
			{/if}
			<label class="field">
				Email
				<input
					placeholder="you@example.com"
					type="email"
					autocomplete="email"
					autocapitalize="none"
					autocorrect="off"
					required
					bind:value={email}
				/>
			</label>
			<label class="field">
				Password
				<input
					type="password"
					autocomplete={authMode === 'sign-up' ? 'new-password' : 'current-password'}
					minlength="8"
					required
					bind:value={password}
				/>
			</label>
			<button
				class="btn primary wide"
				type="submit"
				disabled={busy || !email.trim() || password.length < 8}
			>
				{authMode === 'sign-up' ? 'Create account' : 'Sign in'}
			</button>
		</form>
		<button
			class="link"
			type="button"
			disabled={busy}
			onclick={() => {
				error = null;
				authMode = authMode === 'sign-in' ? 'sign-up' : 'sign-in';
			}}
		>
			{authMode === 'sign-in' ? 'Need an account? Sign up' : 'Already have an account? Sign in'}
		</button>
		<button class="link" type="button" disabled={busy} onclick={back}>
			<ArrowLeft size={17}/> Use email code instead
		</button>
	{:else}
		<h1>Check your email</h1>
		<p class="muted">We sent a 6-digit code to <strong>{email.trim()}</strong>. It expires in 10 minutes. Don't see it? Check your spam or junk folder.</p>
		<form
			onsubmit={(e) => {
				e.preventDefault();
				verify();
			}}
		>
			<label class="field">
				Code
				<input
					class="code"
					inputmode="numeric"
					autocomplete="one-time-code"
					maxlength="6"
					pattern="[0-9]{6}"
					enterkeyhint="done"
					required
					bind:value={code}
				/>
			</label>
			<button class="btn primary wide" type="submit" disabled={busy || code.trim().length !== 6}>
				Sign in
			</button>
		</form>
		<button class="link" type="button" disabled={busy || resendIn > 0} onclick={resendCode}>
			{resendIn > 0 ? `Resend code in ${resendIn}s` : 'Resend code'}
		</button>
		<button class="link" type="button" disabled={busy} onclick={back}>
			Use a different email
		</button>
	{/if}
	{#if notice}
		<p class="muted" role="status">{notice}</p>
	{/if}
	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}
	</div>
	{/key}
	<div class="spacer"></div>
</main>

<style>
	main { overflow: clip; }
	.auth { display: grid; gap: 14px; }
	.code { text-align: center; font-size: 1.45rem; letter-spacing: .28em; }
	form { margin-top: 12px; }
	form {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.wide {
		width: 100%;
	}
</style>
