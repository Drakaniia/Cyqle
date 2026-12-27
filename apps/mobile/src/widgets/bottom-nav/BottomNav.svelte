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
		background: var(--bg);
		box-shadow: 0 8px 24px #24142e1c, 0 2px 5px #24142e0a;
		container-type: inline-size;
	}
	.rail {
		--extra: clamp(52px, 25vw - 28px, 80px);
		--direction: 1;
		display: flex;
		position: relative;
	}
	:global([dir=rtl]) .rail { --direction: -1; }
	.rail::before {
		content: '';
		position: absolute;
		inset-block: 0;
		inset-inline-start: 0;
		width: calc((100% - var(--extra)) / 5 + var(--extra));
		border-radius: 999px;
		background: var(--blush);
		transform: translateX(calc(var(--direction) * var(--index) * (100% - var(--extra))));
		transition: transform var(--slide);
	}
	button {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
		min-height: 48px;
		flex: 1 1 0px;
		border-radius: 999px;
		font-size: .9rem;
		font-weight: 620;
		color: var(--muted);
		transition: flex-basis var(--slide), color 150ms;
	}
	button[aria-current] { flex-basis: var(--extra); color: var(--accent); }
	button:active { background: var(--surface); transform: scale(.96); }
	button :global(svg) { flex: none; }
	span {
		overflow: hidden;
		white-space: nowrap;
		max-width: 0;
		opacity: 0;
		transition: max-width var(--slide), opacity 120ms;
	}
	button[aria-current] span {
		max-width: calc(100% - 28px);
		opacity: 1;
	}
	span::before { content: ''; display: inline-block; width: 7px; }
	@container (width < 292px) or (width < 18rem) {
		.rail { --extra: 0px; }
		span { display: none; }
	}
</style>
