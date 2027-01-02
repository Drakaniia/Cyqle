<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import NavIcon from './NavIcon.svelte';
	import { tabs, type Tab } from './tabs.ts';

	let { active, onSelect }: { active: Tab; onSelect: (tab: Tab) => void } = $props();
</script>

<nav aria-label={t('nav.ariaLabel')}>
	<div class="rail" style:--index={tabs.indexOf(active)}>
		{#each tabs as tab (tab)}
			<button
				type="button"
				aria-label={t(`nav.${tab}`)}
				aria-current={active === tab ? 'page' : undefined}
				onclick={() => onSelect(tab)}
			>
				<NavIcon {tab} active={active === tab} />
				<span aria-hidden="true">{t(`nav.${tab}`)}</span>
			</button>
		{/each}
	</div>
</nav>

<style>
	nav {
		position: fixed;
		inset-inline: max(clamp(8px, 5vw - 8px, 18px), env(safe-area-inset-left), env(safe-area-inset-right));
		bottom: var(--nav-bottom);
		z-index: 20;
		max-width: 436px;
		margin-inline: auto;
		padding: 5px;
		border: 1px solid var(--line);
		border-radius: 999px;
		background: var(--paper);
		box-shadow: 0 6px 26px #631c3617;
		container-type: inline-size;
	}
	.rail { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); position: relative; --direction: 1; }
	:global([dir=rtl]) .rail { --direction: -1; }
	.rail::before {
		content: ''; position: absolute; inset-block: 0; inset-inline-start: 0; width: 20%;
		border-radius: 26px; background: var(--blush);
		transform: translateX(calc(var(--direction) * var(--index) * 100%));
		transition: transform 380ms var(--spring);
	}
	button {
		position: relative; display: grid; place-items: center; align-content: center; gap: 2px;
		min-height: 50px; border-radius: 28px; font-size: clamp(.68rem, 3vw, .76rem); font-weight: 540;
		color: var(--muted);
	}
	button[aria-current] { color: var(--accent); font-weight: 650; }
	button[aria-current] :global(svg) { animation: pop 320ms var(--spring); }
	button:active { transform: scale(.94); }
	@container (width < 17rem) { button { font-size: .64rem; } }
</style>
