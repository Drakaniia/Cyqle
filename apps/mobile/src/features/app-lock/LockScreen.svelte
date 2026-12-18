<!-- App lock screen (roadmap Epic 6.3, spec §3.10, §8.3). Neutral wording, no health cues. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { core, errorText } from '#shared/api/core.ts';

	let {
		biometricEnabled = false,
		biometricAvailable = false,
		onUnlocked
	}: {
		biometricEnabled?: boolean;
		biometricAvailable?: boolean;
		onUnlocked: () => void;
	} = $props();

	let pin = $state('');
	let busy = $state(false);
	let err = $state<string | null>(null);

	async function tryBiometric() {
		if (!biometricEnabled || !biometricAvailable || busy) return;
		busy = true;
		err = null;
		try {
			await core.unlockWithBiometric();
			onUnlocked();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	async function submitPin(e: SubmitEvent) {
		e.preventDefault();
		if (pin.trim().length < 4 || busy) return;
		busy = true;
		err = null;
		try {
			await core.unlockWithPin(pin.trim());
			pin = '';
			onUnlocked();
		} catch (e) {
			err = errorText(e);
			pin = '';
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		if (biometricEnabled && biometricAvailable) {
			void tryBiometric();
		}
	});
</script>

<main class="screen lock-screen">
	<div class="lock-box">
		<h1>Locked</h1>
		<p class="muted">Enter your PIN to continue.</p>

		<form class="pin-form" onsubmit={submitPin}>
			<label for="unlock-pin" class="sr-only">PIN</label>
			<input
				id="unlock-pin"
				type="password"
				inputmode="numeric"
				pattern="[0-9]*"
				minlength="4"
				maxlength="8"
				autocomplete="off"
				bind:value={pin}
				placeholder="PIN"
				disabled={busy}
			/>
			{#if err}
				<p class="error" role="alert">{err}</p>
			{/if}
			<button type="submit" class="btn primary" disabled={busy || pin.trim().length < 4}>
				{busy ? 'Unlocking…' : 'Unlock'}
			</button>
		</form>

		{#if biometricEnabled && biometricAvailable}
			<button type="button" class="btn" onclick={() => void tryBiometric()} disabled={busy}>
				Use biometrics
			</button>
		{/if}
	</div>
</main>

<style>
	.lock-screen {
		justify-content: center;
	}
	.lock-box {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.pin-form {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	input {
		min-height: 52px;
		padding: 0 16px;
		border-radius: var(--radius);
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--surface);
		color: var(--text);
		text-align: center;
		letter-spacing: 0.3em;
		font-size: 1.25rem;
	}
	.error {
		color: var(--danger);
		margin: 0;
	}
	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		padding: 0;
		margin: -1px;
		overflow: hidden;
		clip: rect(0, 0, 0, 0);
		border: 0;
	}
</style>
