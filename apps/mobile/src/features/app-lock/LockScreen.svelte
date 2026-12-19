<!-- App lock screen (roadmap Epic 6.3, spec §3.10, §8.3). Neutral wording, no health cues. -->
<script lang="ts">
	import LockKeyhole from '@lucide/svelte/icons/lock-keyhole';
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
		<div class="mark"><LockKeyhole size={36}/></div>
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
	.mark { display: grid; place-items: center; margin: 0 auto 10px; background: var(--surface); border-radius: 50%; width: 86px; height: 86px; }
	.lock-box { text-align: center; }
	form { margin-top: 14px; }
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
</style>
