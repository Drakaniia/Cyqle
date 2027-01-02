<script lang="ts">
	import Mail from '@lucide/svelte/icons/mail';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import Brand from '#shared/ui/Brand.svelte';
	import { t } from '#shared/i18n/index.ts';
	import { core, errorText } from '#shared/api/core.ts';

	let {
		onSignedIn,
		onBack,
		backLabel,
		partner = false,
		fromOnboarding = false
	}: {
		onSignedIn: () => Promise<void> | void;
		onBack?: () => void;
		backLabel?: string;
		partner?: boolean;
		fromOnboarding?: boolean;
	} = $props();

	let step = $state<'email' | 'code' | 'password'>('email');
	let authMode = $state<'sign-in' | 'sign-up'>('sign-in');
	let email = $state('');
	let password = $state('');
	let name = $state('');
	let code = $state('');
	let codeFocused = $state(false);
	let lastAutoSubmitted = $state('');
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
			lastAutoSubmitted = '';
			resendIn = 60;
			previous = false;
			step = 'code';
		});

	const resendCode = () =>
		run(async () => {
			await core.requestCode(email.trim());
			code = '';
			lastAutoSubmitted = '';
			resendIn = 60;
			notice = 'New code sent.';
		});

	const verify = () =>
		run(async () => {
			const cleaned = code.trim();
			if (cleaned.length !== 6) return;
			await core.verifyCode(email.trim(), cleaned);
			await onSignedIn();
		});

	function handleCodeInput(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const digits = input.value.replace(/\D/g, '').slice(0, 6);
		if (input.value !== digits) input.value = digits;
		code = digits;
		if (digits.length < 6) {
			lastAutoSubmitted = '';
			return;
		}
		if (!busy && lastAutoSubmitted !== digits) {
			lastAutoSubmitted = digits;
			verify();
		}
	}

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
</script>

<main class="screen">
	<header>
		{#if (onBack && !backLabel) || step !== 'email'}
			<button class="icon-btn" aria-label={t('common.back')} onclick={back} disabled={busy}><ArrowLeft size={21}/></button>
		{/if}
		<Brand/>
	</header>
	<div class="spacer"></div>
	{#key step}
	<div class="auth arrive" style:--travel={previous ? '-26px' : '26px'}>
	{#if step === 'email'}
		<h1>{partner ? t('signIn.partnerTitle') : fromOnboarding ? 'Save your cycle profile' : 'Welcome to Cyqle'}</h1>
		<p class="muted">
			{partner ? t('signIn.partnerSubtitle') : fromOnboarding
				? 'Sign in to save your choices and sync them across devices.'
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
		{#if onBack && backLabel}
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
			<div class="field">
				<label for="otp-code">Code</label>
				<div class="otp" class:focused={codeFocused} class:disabled={busy}>
					<input
						id="otp-code"
						class="otp-input"
						type="text"
						inputmode="numeric"
						autocomplete="one-time-code"
						maxlength="6"
						enterkeyhint="done"
						required
						aria-label="6-digit verification code"
						value={code}
						disabled={busy}
						oninput={handleCodeInput}
						onfocus={() => (codeFocused = true)}
						onblur={() => (codeFocused = false)}
					/>
					<div class="otp-boxes" aria-hidden="true">
						{#each [0, 1, 2, 3, 4, 5] as i (i)}
							<span
								class="otp-box"
								class:filled={i < code.length}
								class:active={codeFocused && (i === code.length || (code.length === 6 && i === 5))}
							>
								{code[i] ?? ''}
							</span>
						{/each}
					</div>
				</div>
			</div>
			<button class="btn primary wide" type="submit" disabled={busy || code.length !== 6}>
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
	main {
		overflow: clip;
		background: radial-gradient(ellipse 95% 38% at 50% 0%, var(--blush), transparent), var(--bg);
	}
	header { display: flex; align-items: center; gap: 10px; }
	header button { background: var(--paper); }
	:global([dir=rtl]) header :global(svg) { transform: scaleX(-1); }
	h1 { font-size: clamp(2.15rem, 9.5vw, 2.8rem); }
	.btn:not(.primary) { background: var(--paper); border: 1px solid var(--line); }
	.otp-box.filled { animation: pop 260ms var(--spring); }
	.auth { display: grid; gap: 14px; }
	.otp { position: relative; }
	.otp-input {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		opacity: 0;
		z-index: 1;
		margin: 0;
		padding: 0;
		border: 0;
		cursor: text;
	}
	.otp-input:disabled { cursor: not-allowed; }
	.otp-boxes {
		display: grid;
		grid-template-columns: repeat(6, minmax(0, 1fr));
		gap: 8px;
	}
	.otp-box {
		height: 56px;
		display: grid;
		place-items: center;
		border-radius: 14px;
		background: var(--surface);
		border: 1.5px solid var(--line);
		font-size: 1.45rem;
		font-weight: 650;
		font-variant-numeric: tabular-nums;
		transition: border-color 150ms var(--ease-out), background-color 150ms var(--ease-out);
	}
	.otp-box.filled { border-color: color-mix(in srgb, var(--text) 28%, var(--line)); }
	.otp.focused .otp-box.active {
		border-color: var(--accent);
		box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 28%, transparent);
	}
	.otp.disabled .otp-boxes { opacity: .5; }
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
