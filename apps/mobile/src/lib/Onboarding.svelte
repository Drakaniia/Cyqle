<!-- Onboarding skeleton (roadmap Epic 2.6, spec §1.2, §3.12): consent, the disclaimer, then the
     life stage. Cycle questions join in Epic 3.6. -->
<script lang="ts">
	import { core, errorText, type LifeStage } from '#lib/core.ts';
	import CycleBasicsStep from '#features/cycle-basics/CycleBasicsStep.svelte';

	let { onDone }: { onDone: (stage: LifeStage) => void } = $props();

	let step = $state<'consent' | 'disclaimer' | 'discreet' | 'stage' | 'cycle'>('consent');
	let consent = $state(false);
	let discreetIcon = $state(false);
	let secureScreen = $state(false);
	let stage = $state<LifeStage | null>(null);
	let busy = $state(false);
	let error = $state<string | null>(null);

	async function saveDiscreetStep() {
		busy = true;
		error = null;
		try {
			if (secureScreen) {
				await core.setSecureScreen(true);
			}
			if (discreetIcon) {
				await core.setAppIcon('discreet');
			}
			step = 'stage';
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}

	const stages: { value: LifeStage; label: string; hint: string }[] = [
		{ value: 'period', label: 'Track my cycle', hint: 'Periods, symptoms and predictions' },
		{ value: 'ttc', label: 'Try to conceive', hint: 'Fertile window and test logging up front' },
		{ value: 'pregnancy', label: 'Track a pregnancy', hint: 'Due date and week by week' },
		{ value: 'perimenopause', label: 'Perimenopause', hint: 'Wider ranges for changing cycles' }
	];

	async function finishStage() {
		if (!stage) return;
		busy = true;
		error = null;
		try {
			await core.setLifeStage(stage);
			if (stage === 'pregnancy') {
				onDone(stage);
			} else {
				step = 'cycle';
			}
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}
</script>

<main class="screen">
	{#if step === 'consent'}
		<h1>Your data, your call</h1>
		<p>
			Cyqle stores your cycle and health logs on our servers, encrypted field by field, so they
			follow you across devices and power predictions and reminders.
		</p>
		<p class="muted">
			Because the server holds the encryption keys, a breach of the server and its keys, or a legal
			order, could expose your data. We keep as little as we can, never sell it, and use no ads or
			third-party analytics. You can export or delete everything at any time.
		</p>
		<div class="spacer"></div>
		<label class="check">
			<input type="checkbox" bind:checked={consent} />
			<span>I agree to Cyqle processing my health data as described.</span>
		</label>
		<button class="btn primary" disabled={!consent} onclick={() => (step = 'disclaimer')}>
			Continue
		</button>
	{:else if step === 'disclaimer'}
		<h1>Before you start</h1>
		<p>
			Cyqle estimates your period and fertile days from what you log. These are estimates, not
			medical advice.
		</p>
		<p><strong>Cyqle is not a contraceptive.</strong> Don’t rely on it to prevent pregnancy.</p>
		<p class="muted">If something about your cycle worries you, talk to a clinician.</p>
		<div class="spacer"></div>
		<button class="btn primary" onclick={() => (step = 'discreet')}>I understand</button>
	{:else if step === 'discreet'}
		<h1>Privacy on your phone</h1>
		<p class="muted">
			Optional. You can change these anytime in Privacy settings, or add a PIN and biometric lock
			later.
		</p>
		<label class="check">
			<input type="checkbox" bind:checked={discreetIcon} />
			<span>Use discreet app icon and name ("Planner") on the home screen.</span>
		</label>
		<label class="check">
			<input type="checkbox" bind:checked={secureScreen} />
			<span>Hide screen content in screenshots and the app switcher.</span>
		</label>
		<div class="spacer"></div>
		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}
		<button class="btn primary" disabled={busy} onclick={saveDiscreetStep}>
			{busy ? 'Applying…' : 'Continue'}
		</button>
	{:else if step === 'stage'}
		<h1>What brings you here?</h1>
		<p class="muted">You can change this later in settings.</p>
		<div class="options" role="radiogroup" aria-label="Life stage">
			{#each stages as s (s.value)}
				<button
					class="option"
					role="radio"
					aria-checked={stage === s.value}
					onclick={() => (stage = s.value)}
				>
					<span class="label">{s.label}</span>
					<span class="muted">{s.hint}</span>
				</button>
			{/each}
		</div>
		<div class="spacer"></div>
		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}
		<button class="btn primary" disabled={!stage || busy} onclick={finishStage}>Continue</button>
	{:else}
		<CycleBasicsStep onDone={() => stage && onDone(stage)} />
	{/if}
</main>

<style>
	p {
		margin: 0;
	}
	.check {
		display: flex;
		gap: 12px;
		align-items: flex-start;
	}
	.check input {
		width: 24px;
		height: 24px;
		margin: 0;
		accent-color: var(--accent);
		flex-shrink: 0;
	}
	.options {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.option {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 2px;
		text-align: left;
		padding: 14px 16px;
		border-radius: var(--radius);
		border: 2px solid transparent;
		background: var(--surface);
		color: var(--text);
		transition: transform 120ms var(--ease-out), border-color 120ms ease;
	}
	.option:active {
		transform: scale(0.98);
	}
	.option[aria-checked='true'] {
		border-color: var(--accent);
	}
	.label {
		font-weight: 600;
	}
	@media (prefers-reduced-motion: reduce) {
		.option:active {
			transform: none;
		}
	}
</style>
