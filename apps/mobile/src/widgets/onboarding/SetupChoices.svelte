<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import type { LifeStage } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import { goals, type Scene } from './story.ts';

	let {
		scene, consent = $bindable(), stage = $bindable(), secure = $bindable(), discreet = $bindable(), busy
	}: {
		scene: Scene; consent: boolean; stage: LifeStage | null; secure: boolean; discreet: boolean; busy: boolean;
	} = $props();
</script>

{#if scene === 'consent'}
	<h1>Your health data</h1>
	<div class="terms">
		<p>Cyqle encrypts each health entry on our servers so you can sync devices, get estimates and set reminders.</p>
		<p>We hold the encryption keys. A breach of the servers and keys or a legal order could expose your data.</p>
		<p>We never sell your data or use ads or third-party analytics. You can export or delete your data anytime.</p>
		<p class="safety">Period and fertility estimates aren’t medical advice. <strong>Don’t use Cyqle to prevent pregnancy.</strong> Talk to a clinician if you’re concerned.</p>
		<label class="consent">
			<input type="checkbox" bind:checked={consent}/>
			I agree to Cyqle processing my health data as described.
		</label>
	</div>
{:else if scene === 'stage'}
	<h1>{t('onboarding.goal')}</h1>
	<p class="muted">{t('onboarding.goalHint')}</p>
	<div class="goals" role="radiogroup" aria-label="Tracking goal">
		{#each goals as item (item.value)}
			<label>
				<input type="radio" name="goal" class="sr-only" bind:group={stage} value={item.value}/>
				<span><b>{item.title}</b><small>{item.hint}</small></span>
				<span class="selection">{#if stage === item.value}<Check size={16}/>{/if}</span>
			</label>
		{/each}
	</div>
{:else}
	<h1>{t('onboarding.privacy')}</h1>
	<p class="muted">Choose what others can see on your phone. You can add a PIN or biometrics later in Profile.</p>
	<div class="privacy">
		<label>
			<span><b>Discreet icon</b><small>Show Cyqle as Planner on your home screen.</small></span>
			<input type="checkbox" role="switch" disabled={busy} bind:checked={discreet}/>
		</label>
		<label>
			<span><b>Protect my screen</b><small>Hide content in screenshots and the app switcher.</small></span>
			<input type="checkbox" role="switch" disabled={busy} bind:checked={secure}/>
		</label>
	</div>
{/if}

<style>
	.terms, .goals, .privacy { display: grid; text-align: start; }
	.terms { gap: 10px; font-size: .96rem; line-height: 1.4; }
	.safety { border-inline-start: 3px solid var(--rose); padding-inline-start: 12px; }
	label { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 2px; }
	.consent { font-weight: 580; background: var(--blush); border-radius: 18px; padding: 14px; }
	.goals label, .privacy label { border-bottom: 1px solid var(--line); min-height: 62px; }
	.goals label:last-child, .privacy label:last-child { border-bottom: none; }
	b { font-weight: 590; font-size: 1.1rem; }
	small { display: block; color: var(--muted); font-size: .91rem; }
	.selection { width: 24px; height: 24px; flex: none; border: 1.5px solid var(--muted); border-radius: 50%; display: grid; place-items: center; }
	input:checked ~ .selection { background: var(--accent); border-color: transparent; color: var(--accent-text); animation: pop 300ms var(--spring); }
	input:checked + span b { color: var(--accent); }
	label:has(input[type=radio]:focus-visible) { outline: 2px solid var(--accent); outline-offset: 2px; }
	input[role=switch] {
		appearance: none; width: 50px; height: 30px; padding: 3px;
		border-radius: 20px; background: var(--muted); transition: background 180ms;
	}
	input[role=switch]::before {
		content: ''; display: block; background: var(--paper); border-radius: 50%; width: 24px; height: 24px;
		transition: transform 320ms var(--spring);
	}
	input[role=switch]:checked { background: var(--accent); }
	input[role=switch]:checked::before { transform: translateX(20px); }
	:global([dir=rtl]) input[role=switch]:checked::before { transform: translateX(-20px); }
	@media (max-height: 740px) {
		.terms { gap: 8px; font-size: .91rem; }
		.goals label { padding-block: 7px; }
	}
</style>
