<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { tick } from 'svelte';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Check from '@lucide/svelte/icons/check';
	import Heart from '@lucide/svelte/icons/heart';
	import Droplet from '@lucide/svelte/icons/droplet';
	import Sprout from '@lucide/svelte/icons/sprout';
	import Sun from '@lucide/svelte/icons/sun';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import CalendarHeart from '@lucide/svelte/icons/calendar-heart';
	import { core, errorText, type LifeStage } from '#shared/api/core.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import Brand from '#shared/ui/Brand.svelte';
	import CycleBasicsStep from '#features/cycle-basics/CycleBasicsStep.svelte';
	import WelcomeArt from './WelcomeArt.svelte';

	export interface OnboardingResult {
		stage: LifeStage;
		lastStart: string | null;
		typicalLength: number | null;
	}

	let { onDone, onSignIn, onPartner, signedIn }: {
		onDone: (result: OnboardingResult) => void;
		onSignIn: () => void;
		onPartner: () => void;
		signedIn: boolean;
	} = $props();

	const stages = [
		{ value: 'period', label: 'Track my cycle', hint: 'Periods, symptoms and predictions', icon: Droplet, tone: 'blush' },
		{ value: 'ttc', label: 'Try to conceive', hint: 'Fertile days and test results', icon: Heart, tone: 'ice' },
		{ value: 'pregnancy', label: 'Track a pregnancy', hint: 'Due date and weekly updates', icon: Sprout, tone: 'lilac' },
		{ value: 'perimenopause', label: 'Perimenopause', hint: 'Changes in cycle length and flow', icon: Sun, tone: 'surface' }
	] as const;
	const steps = ['welcome', 'consent', 'disclaimer', 'stage', 'privacy', 'date', 'length'] as const;
	let index = $state(0);
	let previous = $state(false);
	let consent = $state(false);
	let discreet = $state(false);
	let secure = $state(false);
	let stage = $state<LifeStage | null>(null);
	let lastStart = $state<string | null>(null);
	let length = $state<number | undefined>(28);
	let busy = $state(false);
	let error = $state<string | null>(null);
	let content = $state<HTMLDivElement>();
	const step = $derived(steps[index]);
	const total = $derived(stage === 'pregnancy' ? 4 : steps.length - 1);
	const optional = $derived(step === 'date' || step === 'length' || step === 'privacy');
	const ready = $derived(
		step === 'consent' ? consent : step === 'stage' ? stage :
		step === 'date' ? lastStart : step === 'length' ?
			length !== undefined && Number.isInteger(length) && length >= 18 && length <= 60 : true
	);

	export function canGoBack() {
		return index > 0;
	}

	export function back() {
		if (canGoBack() && !busy) void move(-1);
	}

	async function move(by: number) {
		error = null;
		previous = by < 0;
		index += by;
		await tick();
		window.scrollTo(0, 0);
		content?.focus({ preventScroll: true });
	}

	async function advance(skip = false) {
		if (busy) return;
		if (skip && step === 'privacy') discreet = secure = false;
		if (skip && step === 'date') lastStart = null;
		if (skip && step === 'length') length = undefined;
		if (index < total) return move(1);
		if (!stage) return;
		busy = true;
		error = null;
		try {
			if (secure) await core.setSecureScreen(true);
			if (discreet) await core.setAppIcon('discreet');
			const result = {
				stage,
				lastStart: stage === 'pregnancy' ? null : lastStart,
				typicalLength: stage === 'pregnancy' ? null : length ?? null
			};
			if (signedIn) {
				await core.setLifeStage(stage);
				if (result.lastStart || result.typicalLength) {
					if (!await trackingStore.saveCycleBasics(result.lastStart, result.typicalLength)) {
						error = trackingStore.error ?? 'Couldn’t save your cycle. Please try again.';
						return;
					}
				}
			}
			onDone(result);
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}
</script>

<main class="screen setup">
	<header>
		{#if index === 0}
			<Brand/>
			{#if !signedIn}<button class="link" onclick={onSignIn}>{t('common.signIn')}</button>{/if}
		{:else}
			<button class="icon-btn" aria-label={t('common.back')} disabled={busy} onclick={back}><ArrowLeft/></button>
			<div class="progress" role="progressbar" aria-label="Setup" aria-valuemin="0" aria-valuenow={index} aria-valuemax={total}>
				<div style:width="{index / total * 100}%"></div>
			</div>
			<span>{index} / {total}</span>
		{/if}
	</header>

	{#key step}
		<div class="question arrive" class:welcome={!index} style:--travel={previous ? '-26px' : '26px'} bind:this={content} tabindex="-1">
			{#if step === 'welcome'}
				<WelcomeArt />
				<h1>Get to know<br/>your cycle<span>.</span></h1>
				<p class="muted">{t('onboarding.welcome')}</p>
			{:else if step === 'consent'}
				<div class="badge"><ShieldCheck size={32}/></div>
				<h1>{t('onboarding.dataTitle')}</h1>
				<p>Cyqle stores your cycle and health logs on our servers, encrypted field by field, so they follow you across devices and power predictions and reminders.</p>
				<p class="muted">Because the server holds the encryption keys, a breach of the server and its keys, or a legal order, could expose your data.</p>
				<p>We keep as little as we can, never sell it, and use no ads or third-party analytics. You can export or delete everything at any time.</p>
				<label class="choice consent">
					<input type="checkbox" bind:checked={consent} />
					I agree to Cyqle processing my health data as described.
				</label>
			{:else if step === 'disclaimer'}
				<div class="badge"><CalendarHeart size={32}/></div>
				<h1>{t('onboarding.disclaimerTitle')}</h1>
				<p>Cyqle estimates your period and fertile days from what you log. These estimates aren’t medical advice.</p>
				<p class="choice"><strong>Cyqle is not a contraceptive. Don’t rely on it to prevent pregnancy.</strong></p>
				<p class="muted">If something about your cycle worries you, talk to a clinician.</p>
			{:else if step === 'stage'}
				<h1>{t('onboarding.goal')}</h1>
				<p class="muted">{t('onboarding.goalHint')}</p>
				{#each stages as item (item.value)}
					<label class="choice" class:chosen={stage === item.value}>
						<span class="badge" style:background="var(--{item.tone})"><item.icon size={23}/></span>
						<span><b>{item.label}</b><small>{item.hint}</small></span>
						<input type="radio" bind:group={stage} value={item.value} />
					</label>
				{/each}
			{:else if step === 'privacy'}
				<div class="badge"><EyeOff size={32}/></div>
				<h1>{t('onboarding.privacy')}</h1>
				<p class="muted">Choose how Cyqle appears on your phone. You can also add a PIN or biometrics later in Profile.</p>
				<label class="choice">
					<span><b>Discreet icon</b><small>Show a planner icon and the name “Planner” on your home screen.</small></span>
					<input type="checkbox" bind:checked={discreet} />
				</label>
				<label class="choice">
					<span><b>Protect my screen</b><small>Hide app content in screenshots and the app switcher.</small></span>
					<input type="checkbox" bind:checked={secure} />
				</label>
			{:else}
				<CycleBasicsStep question={step} bind:lastStart bind:length />
			{/if}
		</div>
	{/key}

	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<footer>
		<button class="btn primary" disabled={!ready || busy} onclick={() => advance()}>
			{busy ? 'Saving…' : !index ? t('onboarding.getStarted') : step === 'disclaimer' ? t('onboarding.understand') : step === 'length' && ready ? t('onboarding.useLength', { days: length }) : index === total ? t('onboarding.cycle.save') : t('common.continue')}
			{#if index === total}<Check size={20}/>{:else}<ArrowRight size={20}/>{/if}
		</button>
		{#if !index}
			<button type="button" class="link" onclick={onPartner}><CalendarHeart size={19} aria-hidden="true"/> {t('onboarding.joinPartner')}</button>
		{/if}
		{#if optional}
			<button class="link" disabled={busy} onclick={() => advance(true)}>{t('onboarding.cycle.skip')}</button>
		{/if}
	</footer>
</main>

<style>
	.setup { overflow: clip; gap: 22px; }
	header { display: flex; align-items: center; justify-content: space-between; gap: 18px; font-weight: 600; }
	.progress, .progress div { height: 7px; border-radius: 10px; background: var(--surface); flex: 1; }
	.progress div { background: var(--rose); transition: width 400ms var(--spring); }
	.question, footer { display: flex; flex-direction: column; gap: 14px; }
	.question { flex: 1; outline: 0; }
	.welcome { text-align: center; padding-bottom: 3dvh; }
	.welcome h1 { font-size: clamp(2.6rem, 11.8vw, 3.5rem); line-height: 1; }
	.welcome h1 span { color: var(--rose); }
	.welcome p { max-width: 30ch; margin-inline: auto; font-size: 1.1rem; }
	.badge { background: var(--blush); display: grid; place-items: center; height: 64px; aspect-ratio: 1; border-radius: 50%; align-self: flex-start; }
	.choice { display: flex; align-items: center; padding: 16px 14px; border-radius: var(--radius); gap: 12px; border: 1px solid var(--line); }
	label { cursor: pointer; }
	.choice .badge { height: 44px; align-self: center; }
	.choice span + input { margin-inline-start: auto; }
	.choice.chosen, .choice:has(input:checked) { border-color: var(--accent); background: color-mix(in srgb, var(--blush) 46%, var(--bg)); }
	.consent { margin-top: auto; font-weight: 520; }
	b { font-size: 1.07rem; font-weight: 630; }
	small { display: block; color: var(--muted); font-size: .9rem; }
	footer { gap: 6px; }
	@media (max-height: 700px) {
		.setup { gap: 12px; padding-block: calc(10px + env(safe-area-inset-top, 0px)) calc(10px + env(safe-area-inset-bottom, 0px)); }
		.question { gap: 10px; }
	}
	.btn { min-height: 58px; font-size: 1.12rem; gap: 12px; }
</style>
