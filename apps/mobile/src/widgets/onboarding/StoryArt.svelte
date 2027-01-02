<script lang="ts">
	import { tick } from 'svelte';
	import type { LifeStage } from '#shared/api/core.ts';
	import { formatShortDate } from '#shared/lib/dates.ts';
	import Bloom from '#shared/ui/Bloom.svelte';
	import { goals, type Scene } from './story.ts';

	let { scene, stage, consent, secure, discreet, lastStart, length }: {
		scene: Scene; stage: LifeStage | null; consent: boolean; secure: boolean;
		discreet: boolean; lastStart: string | null; length: number | undefined;
	} = $props();

	const choice = $derived(goals.findIndex(g => g.value === stage));
	const goal = $derived(goals[choice]);
	const turn = $derived({
		welcome: 0, consent: consent ? 51 : 23, stage: 80 + choice * 42,
		date: lastStart ? 222 : 180, length: 245 + (length ?? 28) * 3, privacy: 435
	}[scene]);
	const spread = $derived(scene === 'consent' ? (consent ? 1 : .54)
		: scene === 'stage' ? goal?.spread ?? .48 : scene === 'date' && !lastStart ? .6 : 1);
	let flower: HTMLDivElement;
	let flight: Animation | undefined;

	// Carry the same flower between layouts even when a question wraps.
	$effect.pre(() => {
		const next = scene;
		if (!flower || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		const from = flower.getBoundingClientRect();
		void tick().then(() => {
			if (!flower || scene !== next) return;
			flight?.cancel();
			const to = flower.getBoundingClientRect();
			if (!to.width || !from.width) return;
			flight = flower.animate([
				{ transform: `translate(${from.x - to.x}px,${from.y - to.y}px) scale(${from.width / to.width})` },
				{ transform: 'none' }
			], { duration: 520, easing: 'cubic-bezier(.22,1,.36,1)' });
		});
	});
</script>

<div class="scene art-{scene}" aria-hidden="true" class:secure={scene === 'privacy' && secure}>
	<div class="set">
		{#if scene === 'welcome' || scene === 'stage'}
			<svg class="orbit" viewBox="-180 -180 360 360" fill="none">
				<g transform="rotate(-24)">
					<ellipse rx="204" ry="93" stroke="currentColor" stroke-opacity=".3" stroke-width=".8"/>
					<circle cx="-181" cy="43" r="5" fill="var(--rose)"/>
					<circle cx="162" cy="-56" r="3.5" fill="var(--accent)"/>
				</g>
				<circle r="162" stroke="currentColor" stroke-dasharray=".6 9" stroke-linecap="round" stroke-width="2" opacity=".45"/>
			</svg>
		{:else if scene === 'consent'}
			<svg class="shield" viewBox="0 0 160 160">
				<path d="M80 6 Q102 24 143 29 V71 Q142 121 80 154 Q18 121 17 71 V29 Q58 24 80 6Z" fill="var(--blush)" stroke="var(--paper)" stroke-width="4"/>
			</svg>
		{:else if scene === 'privacy'}
			<div class="phone">
				<div class="app" class:discreet><span>{discreet ? 'Planner' : 'Cyqle'}</span></div>
				<div class="mock"><i></i><i></i><i></i></div>
			</div>
		{:else if scene === 'date'}
			{#key lastStart}<div class="date-page">{lastStart ? formatShortDate(lastStart) : 'Day 1'}</div>{/key}
		{/if}

		<div class="flower" bind:this={flower}>
			<div class="spin">
				<Bloom size={320} color={goal && scene !== 'welcome' && scene !== 'consent' ? goal.color : '#ed3466'} {turn} {spread} detailed/>
			</div>
		</div>
		{#if scene === 'length'}
			<div class="counter">
				{#key length}<b>{length ?? '–'}</b>{/key}
				<span>days</span>
			</div>
		{/if}
	</div>
</div>

<style>
	.scene {
		display: grid; place-items: center; position: relative; flex: 1;
		--size: min(100%, 45dvh, 390px);
	}
	.set { width: var(--size); aspect-ratio: 1; position: relative; display: grid; place-items: center; }
	.orbit, .shield { position: absolute; inset: 0; width: 100%; overflow: visible; color: var(--accent); }
	.orbit { animation: revolve 1.1s var(--ease-out); }
	.flower { position: absolute; width: 86%; transform-origin: 0 0; }
	.spin { filter: drop-shadow(0 12px 10px #980d4321); }
	.spin :global(svg) { width: 100%; height: auto; }
	.art-welcome .spin :global(svg) { animation: unfold 1050ms var(--ease-out); }
	.art-consent { --size: clamp(80px, 15dvh, 150px); }
	.art-consent .flower { width: 57%; top: 19%; }
	.art-stage { --size: clamp(104px, 22dvh, 225px); }
	.art-date { --size: clamp(70px, 12dvh, 112px); }
	.art-date .flower { width: 80%; left: -46%; top: 8%; }
	.date-page {
		position: absolute; right: -36%; top: 15%; width: max(102%, 86px); height: 72%; display: grid; padding-inline-start: 6px;
		place-items: center; border-radius: 14px; background: var(--paper); border-top: 12px solid var(--rose);
		transform: rotate(8deg); box-shadow: 0 6px 12px #7e163314; font: 570 .94rem var(--display);
	}
	.art-length { --size: min(88%, 35dvh, 330px); }
	.art-length .flower { width: 100%; }
	.counter {
		position: absolute; display: grid; place-content: center; width: 54%; aspect-ratio: 1; text-align: center;
		border-radius: 50%; background: var(--bg); color: var(--accent); box-shadow: 0 4px 24px #8a103844;
	}
	.counter { animation: pop 400ms var(--spring); }
	.counter b { font: 450 clamp(3rem, 8dvh, 4.8rem)/1 var(--display); letter-spacing: -.06em; animation: count 160ms var(--ease-out); }
	.art-privacy { --size: clamp(140px, 29dvh, 262px); }
	.phone {
		position: absolute; inset: 3% 20% 0; border: 5px solid var(--paper); border-radius: 18% / 11%;
		background: linear-gradient(145deg, var(--blush), var(--lilac)); box-shadow: 0 12px 30px #5b062520;
	}
	.phone::before { content: ''; position: absolute; inset: 5% 35% auto; height: 4%; border-radius: 30px; background: var(--text); }
	.app { position: absolute; inset: 19% 27% auto; aspect-ratio: 1; background: var(--paper); border-radius: 23%; }
	.app span { position: absolute; white-space: nowrap; top: 104%; left: 50%; transform: translateX(-50%); font-size: .76rem; }
	.discreet::before { content: '17'; display: grid; place-items: center; position: absolute; inset: 10%; border-top: 7px solid var(--sky); font-weight: 620; }
	.art-privacy .flower { width: 23%; top: 24%; transition: opacity 200ms; }
	.phone:has(.discreet) + .flower { opacity: 0; }
	.mock { position: absolute; inset: 70% 10% 9%; background: var(--paper); border-radius: 10px; display: grid; gap: 12%; padding: 7%; }
	i { background: var(--blush); border-radius: 8px; }
	i:last-child { width: 70%; }
	.mock, .app { transition: filter 240ms; }
	.secure .mock { filter: blur(6px); }
	@media (max-height: 680px) {
		.art-welcome { --size: min(100%, 39dvh); }
		.art-date { --size: 66px; }
		.art-consent { --size: 72px; }
		.art-stage { --size: 18dvh; }
		.art-privacy { --size: 26dvh; }
	}
	@media (prefers-reduced-motion: no-preference) {
		.spin { transform: rotate(var(--tilt, 0deg)); transition: transform 360ms var(--ease-out); }
		:global([data-pulling]) .spin { transition: none; }
		.shield, .phone, .date-page { animation: pop 440ms var(--spring); }
	}
	@keyframes unfold { from { transform: scale(.52) rotate(-55deg); opacity: 0; } }
	@keyframes revolve { from { transform: rotate(45deg); opacity: 0; } }
	@keyframes count { from { transform: translateY(5px); opacity: .7; } }
</style>
