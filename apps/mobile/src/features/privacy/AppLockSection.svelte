<script lang="ts">
	import type { AppIcon, DiscreetStatus, LockStatus } from '#shared/api/core.ts';

	let {
		lock,
		discreet,
		busy,
		onEnableLock,
		onDisableLock,
		onToggleSecureScreen,
		onChooseIcon
	}: {
		lock: LockStatus | null;
		discreet: DiscreetStatus | null;
		busy: boolean;
		onEnableLock: (pin: string, biometricEnabled: boolean, timeoutSecs: number) => Promise<boolean>;
		onDisableLock: (timeoutSecs: number) => Promise<void>;
		onToggleSecureScreen: () => Promise<void>;
		onChooseIcon: (icon: AppIcon) => Promise<void>;
	} = $props();

	let pinDraft = $state('');
	let bioDraft = $state(false);
	let timeoutDraft = $state(60);

	$effect(() => {
		if (lock) {
			bioDraft = lock.biometricEnabled;
			timeoutDraft = lock.timeoutSecs;
		}
	});

	const timeouts = [
		{ secs: 0, label: 'Immediately' },
		{ secs: 60, label: 'After 1 minute' },
		{ secs: 300, label: 'After 5 minutes' },
		{ secs: 900, label: 'After 15 minutes' }
	];

	async function submitLock(e: SubmitEvent) {
		e.preventDefault();
		if (pinDraft.trim().length < 4) return;
		const ok = await onEnableLock(pinDraft.trim(), bioDraft, timeoutDraft);
		if (ok) pinDraft = '';
	}
</script>

<section class="block">
	<h3>App lock</h3>
	<p class="muted">
		Locks your local cache behind a PIN and optional biometrics. Your PIN never leaves this device.
	</p>

	{#if lock?.enabled}
		<div class="card">
			<p class="strong">App lock is on</p>
			<p class="muted">
				Auto-lock: {timeouts.find((t) => t.secs === lock?.timeoutSecs)?.label ??
					`${lock.timeoutSecs}s`}
				{lock.biometricEnabled ? ' · Biometrics enabled' : ''}
			</p>
			<button
				type="button"
				class="btn"
				onclick={() => void onDisableLock(timeoutDraft)}
				disabled={busy}
			>
				Turn off app lock
			</button>
		</div>
	{:else}
		<form class="card" onsubmit={submitLock}>
			<label for="setup-pin">Set a 4 to 8 digit PIN</label>
			<input
				id="setup-pin"
				type="password"
				inputmode="numeric"
				pattern="[0-9]*"
				minlength="4"
				maxlength="8"
				autocomplete="off"
				bind:value={pinDraft}
				placeholder="Enter PIN"
			/>
			<label for="lock-timeout">Auto-lock timeout</label>
			<select id="lock-timeout" bind:value={timeoutDraft}>
				{#each timeouts as opt (opt.secs)}
					<option value={opt.secs}>{opt.label}</option>
				{/each}
			</select>
			{#if lock?.biometricAvailable}
				<label class="check-row">
					<input type="checkbox" bind:checked={bioDraft} />
					<span>Allow biometric unlock (gates the local cache key)</span>
				</label>
			{/if}
			<button
				type="submit"
				class="btn primary"
				disabled={busy || pinDraft.trim().length < 4}
			>
				Enable app lock
			</button>
		</form>
	{/if}
</section>

<section class="block">
	<h3>Discreet mode</h3>
	<div class="card">
		<label class="check-row">
			<input
				type="checkbox"
				checked={discreet?.secureScreen ?? false}
				disabled={busy}
				onchange={() => void onToggleSecureScreen()}
			/>
			<span>Hide screen in screenshots and app switcher</span>
		</label>
		<div class="icon-row">
			<button
				type="button"
				class="btn"
				class:primary={discreet?.icon === 'default'}
				disabled={busy}
				onclick={() => void onChooseIcon('default')}
			>
				Cyqle icon
			</button>
			<button
				type="button"
				class="btn"
				class:primary={discreet?.icon === 'discreet'}
				disabled={busy}
				onclick={() => void onChooseIcon('discreet')}
			>
				Planner (discreet)
			</button>
		</div>
	</div>
</section>

<style>
	h3 {
		margin: 0;
		font-size: 1rem;
	}
	p {
		margin: 0;
	}
	.block {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.card {
		background: var(--surface);
		border-radius: 14px;
		padding: 14px;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.strong {
		font-weight: 600;
	}
	input[type='password'],
	select {
		min-height: 44px;
		padding: 0 12px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--bg);
		color: var(--text);
	}
	.check-row {
		display: flex;
		align-items: center;
		gap: 10px;
		cursor: pointer;
	}
	.check-row input {
		min-width: 18px;
		min-height: 18px;
	}
	.icon-row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 8px;
	}
</style>
