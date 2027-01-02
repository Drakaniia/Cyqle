<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { tick } from 'svelte';
	import ChevronsLeft from '@lucide/svelte/icons/chevrons-left';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Check from '@lucide/svelte/icons/check';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import CalendarHeart from '@lucide/svelte/icons/calendar-heart';
	import StoryArt from './StoryArt.svelte';
	import SetupChoices from './SetupChoices.svelte';
	import { swipe } from './swipe.ts';
	import { scenes } from './story.ts';
	import { core, errorText, type LifeStage } from '#shared/api/core.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import Brand from '#shared/ui/Brand.svelte';
	import CycleBasicsStep from '#features/cycle-basics/CycleBasicsStep.svelte';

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
	let appliedSecure = false;
	let appliedDiscreet = false;
	let content = $state<HTMLDivElement>();
	const steps = $derived(scenes(stage));
	const step = $derived(steps[index]);
	const total = $derived(steps.length - 1);
	const optional = $derived(step === 'date' || step === 'length' || step === 'privacy');
	const ready = $derived.by(() => {
		switch (step) {
			case 'consent': return consent;
			case 'stage': return !!stage;
			case 'date': return !!lastStart;
			case 'length': return length !== undefined && Number.isInteger(length) && length >= 18 && length <= 60;
			default: return true;
		}
	});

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
		if (busy || (!skip && !ready) || (skip && !optional)) return;
		if (skip && step === 'privacy') discreet = secure = false;
		if (skip && step === 'date') lastStart = null;
		if (skip && step === 'length') length = undefined;
		if (index < total) return move(1);
		if (!stage) return;
		busy = true;
		error = null;
		try {
			if (secure !== appliedSecure) {
				await core.setSecureScreen(secure);
				appliedSecure = secure;
			}
			if (discreet !== appliedDiscreet) {
				await core.setAppIcon(discreet ? 'discreet' : 'default');
				appliedDiscreet = discreet;
			}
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

	function turn(direction: number) {
		if (direction < 0) back();
		else if (index < total && ready) void advance();
	}
</script>

<main class="screen setup" class:opening={!index} use:swipe={turn}>
	<header>
		{#if !index}
			<Brand/>
			{#if !signedIn}<button class="link" onclick={onSignIn}>{t('common.signIn')}</button>{/if}
		{:else}
			<button class="icon-btn" aria-label="Back" disabled={busy} onclick={back}><ArrowLeft size={21}/></button>
			<div class="progress" role="progressbar" aria-label="Setup" aria-valuemin="0" aria-valuenow={index} aria-valuemax={total}>
				<div style:transform="scaleX({index / total})"></div>
			</div>
			{#if optional}
				<button class="link" disabled={busy} onclick={() => advance(true)}>{t('onboarding.cycle.skip')}</button>
			{:else}
				<span>{index} / {total}</span>
			{/if}
		{/if}
	</header>

	<StoryArt scene={step} {stage} {consent} {secure} {discreet} {lastStart} {length}/>
	<div class="copy">
		{#key step}
			<div class="question" class:welcome={!index} style:--travel={previous ? '-40px' : '40px'} bind:this={content} tabindex="-1">
				{#if step === 'welcome'}
					<h1>Get to know<br/>your cycle</h1>
					<p class="muted">{t('onboarding.welcome')}</p>
				{:else if step === 'date' || step === 'length'}
					<CycleBasicsStep question={step} bind:lastStart bind:length />
				{:else}
					<SetupChoices scene={step} bind:consent bind:stage bind:discreet bind:secure {busy}/>
				{/if}
			</div>
		{/key}
	</div>

	{#if error}<p class="error" role="alert">{error}</p>{/if}
	<footer>
		<button class="btn primary" disabled={!ready || busy} onclick={() => advance()}>
			{#if !index}<ChevronsLeft class="cue" size={20}/>{/if}
			{busy ? 'Saving…' : !index ? t('onboarding.getStarted') : step === 'consent' ? t('onboarding.understand') : step === 'length' && ready ? t('onboarding.useLength', { days: length }) : index === total ? t('onboarding.cycle.save') : t('common.continue')}
			{#if index === total}<Check size={20}/>{:else if index}<ArrowRight size={20}/>{/if}
		</button>
		{#if !index}
			<button class="link" onclick={onPartner}><CalendarHeart size={18}/> {t('onboarding.joinPartner')}</button>
		{/if}
	</footer>
</main>

<style>
	.setup {
		overflow: clip; gap: clamp(14px, 2.4dvh, 24px); touch-action: pan-y pinch-zoom;
		background: radial-gradient(ellipse 85% 42% at 50% 0%, color-mix(in srgb, var(--blush) 69%, transparent), transparent), var(--bg);
	}
	.opening { background: radial-gradient(ellipse 84% 43% at 50% 30%, var(--blush), transparent), var(--bg); }
	header { display: flex; align-items: center; justify-content: space-between; gap: 18px; font-weight: 560; }
	.icon-btn { margin-inline-start: -8px; }
	.progress { height: 4px; border-radius: 8px; background: var(--line); flex: 1; }
	.progress div { height: 100%; border-radius: inherit; transform-origin: left; background: var(--accent); transition: transform 440ms var(--ease-out); }
	:global([dir=rtl]) .progress div { transform-origin: right; }
	:global([dir=rtl]) button :global(svg) { transform: scaleX(-1); }
	.question, footer { display: flex; flex-direction: column; gap: 12px; }
	.question { outline: 0; text-align: center; }
	.question :global(h1) { font-size: clamp(1.9rem, 8.6vw, 2.55rem); line-height: 1.06; }
	.question :global(.muted) { max-width: 36ch; margin-inline: auto; text-wrap: pretty; }
	.welcome { padding-bottom: 2.5dvh; gap: 18px; }
	.welcome h1 { font-size: clamp(2.8rem, 13.8vw, 4.05rem); line-height: .98; }
	.welcome p.muted { max-width: 29ch; font-size: 1.12rem; }
	footer { gap: 6px; }
	.btn { min-height: 58px; font-size: 1.1rem; gap: 12px; }
	@media (max-height: 740px) {
		.setup { gap: 8px; padding-block: calc(10px + env(safe-area-inset-top, 0px)) calc(12px + env(safe-area-inset-bottom, 0px)); }
		.question { gap: 8px; }
		.welcome { padding-bottom: 1dvh; }
	}
	@media (prefers-reduced-motion: no-preference) {
		.copy { transform: translateX(calc(var(--pull, 0px) * .4)); transition: transform 320ms var(--ease-out); }
		.setup:global([data-pulling]) .copy { transition: none; }
		.question { animation: arrive 330ms var(--ease-out); }
		.opening :global(.cue) { animation: hint 800ms ease-in-out 850ms 2; }
		@keyframes hint { 50% { translate: -6px; } }
	}
</style>
