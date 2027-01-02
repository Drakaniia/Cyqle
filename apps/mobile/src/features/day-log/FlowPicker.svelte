<script lang="ts">
	import Droplet from '@lucide/svelte/icons/droplet';
	import Minus from '@lucide/svelte/icons/minus';
	import { t } from '#shared/i18n/index.ts';
	import type { Flow } from '#entities/tracking/types.ts';

	let { flow = $bindable(), disabled, locale }: {
		flow: Flow | null; disabled: boolean; locale: string;
	} = $props();

	const levels = [null, 'spotting', 'light', 'medium', 'heavy'] as const;
	const colors = ['transparent', '#ffc1d9', '#ff88ae', '#ee477d', '#ac2155'];
</script>

<section>
	<h2>{t('log.flow', undefined, locale)}</h2>
	<div class="levels" style:--index={levels.indexOf(flow)}>
		{#each levels as level, i (level)}
			<button type="button" aria-pressed={flow === level} {disabled} onclick={() => flow = level}>
				<span>
					{#if level}
						<Droplet size={15 + i * 3} fill={colors[i]} strokeWidth={1.5}/>
					{:else}
						<Minus size={20}/>
					{/if}
				</span>
				{t(`log.flow.${level ?? 'none'}`, undefined, locale)}
			</button>
		{/each}
	</div>
</section>

<style>
	.levels { display: grid; grid-template-columns: repeat(5, minmax(0,1fr)); margin-top: 14px; position: relative; isolation: isolate; --direction: 1; }
	:global([dir=rtl]) .levels { --direction: -1; }
	.levels::before {
		content: ''; position: absolute; z-index: -1; width: 20%; inset-inline-start: 0; inset-block: 0;
		border-radius: 32px; background: var(--blush); transform: translateX(calc(100% * var(--index) * var(--direction)));
		transition: transform 360ms var(--spring);
	}
	button { padding-block: 8px 14px; display: flex; flex-direction: column; align-items: center; gap: 7px; font-size: clamp(.74rem, 3.6vw, .92rem); font-weight: 520; }
	span { width: min(94%, 60px); aspect-ratio: 1; display: grid; place-items: center; border-radius: 50%; }
	button[aria-pressed=true] span { background: var(--paper); animation: pop 400ms var(--spring); }
	button[aria-pressed=true] { color: var(--accent); font-weight: 650; }
</style>
