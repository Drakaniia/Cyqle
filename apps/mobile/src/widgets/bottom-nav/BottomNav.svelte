<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import ChartNoAxesColumn from '@lucide/svelte/icons/chart-no-axes-column';
	import CircleDot from '@lucide/svelte/icons/circle-dot';
	import Plus from '@lucide/svelte/icons/plus';
	import UserRound from '@lucide/svelte/icons/user-round';
	import { t } from '#shared/i18n/index.ts';

	export type Tab = 'home' | 'calendar' | 'log' | 'insights' | 'profile';
	let { active, onSelect }: { active: Tab; onSelect: (tab: Tab) => void } = $props();
	const tabs = [
		{ id: 'home', icon: CircleDot },
		{ id: 'calendar', icon: CalendarDays },
		{ id: 'log', icon: Plus },
		{ id: 'insights', icon: ChartNoAxesColumn },
		{ id: 'profile', icon: UserRound }
	] as const;
</script>

<nav aria-label={t('nav.ariaLabel')}>
	{#each tabs as tab (tab.id)}
		<button class:log={tab.id === 'log'} aria-current={active === tab.id ? 'page' : undefined} onclick={() => onSelect(tab.id)}>
			<span class="symbol"><tab.icon size={tab.id === 'log' ? 30 : 23} strokeWidth={active === tab.id ? 2.6 : 2}/></span>
			<span class:sr-only={tab.id === 'log'}>{t(`nav.${tab.id}`)}</span>
		</button>
	{/each}
</nav>

<style>
	nav {
		position: fixed; inset: auto 0 0; z-index: 20;
		display: grid; grid-template-columns: repeat(5, minmax(0, 1fr));
		background: var(--bg); border-top: 1px solid var(--line);
		max-width: 500px; margin: auto; min-height: var(--nav-height);
		padding: 5px 6px calc(8px + env(safe-area-inset-bottom, 0px));
	}
	button { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; font-weight: 520; color: var(--muted); font-size: .76rem; }
	.symbol { display: grid; place-items: center; }
	.log .symbol { background: var(--text); color: var(--bg); width: 52px; height: 52px; border-radius: 50%; }
	button[aria-current] { font-weight: 700; color: var(--text); }
	button[aria-current] .symbol { animation: pop 460ms var(--spring); }
	.log[aria-current] .symbol { background: var(--rose); color: #211d2b; }
</style>
