<script lang="ts">
	import { core, errorText } from '#lib/core.ts';

	let { onSignedIn }: { onSignedIn: () => void } = $props();

	let step = $state<'email' | 'code'>('email');
	let email = $state('');
	let code = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);

	async function run(action: () => Promise<void>) {
		busy = true;
		error = null;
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
			step = 'code';
		});

	const verify = () =>
		run(async () => {
			await core.verifyCode(email.trim(), code.trim());
			onSignedIn();
		});

	const google = () =>
		run(async () => {
			await core.signInWithGoogle();
			onSignedIn();
		});
</script>

<main class="screen">
	<div class="spacer"></div>
	{#if step === 'email'}
		<h1>Welcome to Cyqle</h1>
		<p class="muted">Sign in to keep your cycle data safe across devices.</p>
		<form
			onsubmit={(e) => {
				e.preventDefault();
				sendCode();
			}}
		>
			<label class="field">
				Email
				<input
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
				Email me a code
			</button>
		</form>
		<button class="btn wide" type="button" disabled={busy} onclick={google}>
			Continue with Google
		</button>
	{:else}
		<h1>Check your email</h1>
		<p class="muted">We sent a 6-digit code to <strong>{email.trim()}</strong>. It expires in 10 minutes.</p>
		<form
			onsubmit={(e) => {
				e.preventDefault();
				verify();
			}}
		>
			<label class="field">
				Code
				<input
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
		<button class="link" type="button" disabled={busy} onclick={() => (step = 'email')}>
			Use a different email
		</button>
	{/if}
	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}
	<div class="spacer"></div>
</main>

<style>
	form {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.wide {
		width: 100%;
	}
</style>
