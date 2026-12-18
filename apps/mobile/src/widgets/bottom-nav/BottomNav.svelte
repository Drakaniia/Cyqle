<script lang="ts">
	import { t } from '#shared/i18n/index.ts';

	export type Tab = 'home' | 'calendar' | 'insights' | 'log';

	let {
		active,
		onSelect
	}: {
		active: Tab;
		onSelect: (tab: Tab) => void;
	} = $props();

	const tabs: { id: Tab; labelKey: 'nav.home' | 'nav.calendar' | 'nav.insights' | 'nav.log' }[] = [
		{ id: 'home', labelKey: 'nav.home' },
		{ id: 'calendar', labelKey: 'nav.calendar' },
		{ id: 'insights', labelKey: 'nav.insights' },
		{ id: 'log', labelKey: 'nav.log' }
	];
</script>

<nav class="nav" aria-label={t('nav.ariaLabel')}>
	<div class="inner">
		{#each tabs as tab (tab.id)}
			<button
				type="button"
				class="tab"
				aria-current={active === tab.id ? 'page' : undefined}
				onclick={() => onSelect(tab.id)}
			>
				<svg class="icon" viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
					{#if tab.id === 'home'}
						<circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="2" />
						<circle cx="12" cy="12" r="3" fill="currentColor" />
					{:else if tab.id === 'calendar'}
						<rect
							x="3.5"
							y="5"
							width="17"
							height="15.5"
							rx="3"
							fill="none"
							stroke="currentColor"
							stroke-width="2"
						/>
						<path d="M3.5 9.5h17M8 3v4M16 3v4" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
					{:else if tab.id === 'insights'}
						<path
							d="M4 18V12M10 18V7M16 18V10M21 18V5"
							stroke="currentColor"
							stroke-width="2"
							stroke-linecap="round"
						/>
					{:else}
						<path
							d="M12 5v14M5 12h14"
							stroke="currentColor"
							stroke-width="2.2"
							stroke-linecap="round"
						/>
					{/if}
				</svg>
				<span class="label">{t(tab.labelKey)}</span>
			</button>
		{/each}
	</div>
</nav>

<style>
	.nav {
		position: fixed;
		left: 0;
		right: 0;
		bottom: 0;
		background: var(--bg);
		border-top: 1px solid color-mix(in srgb, var(--muted) 25%, transparent);
		padding-bottom: env(safe-area-inset-bottom, 0px);
		z-index: 20;
	}
	.inner {
		max-width: 480px;
		margin: 0 auto;
		display: grid;
		grid-template-columns: repeat(4, 1fr);
		gap: 4px;
		padding: 6px 12px;
	}
	.tab {
		min-height: 48px;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 2px;
		border: 0;
		border-radius: 12px;
		background: transparent;
		color: var(--muted);
		transition:
			transform 120ms var(--ease-out),
			color 120ms ease,
			background-color 120ms ease;
	}
	.tab:active {
		transform: scale(0.96);
	}
	.tab[aria-current='page'] {
		color: var(--accent);
		background: color-mix(in srgb, var(--accent) 12%, transparent);
	}
	.label {
		font-size: 0.78rem;
		font-weight: 600;
	}
	@media (prefers-reduced-motion: reduce) {
		.tab:active {
			transform: none;
		}
	}
</style>
