<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import ChartNoAxesColumn from '@lucide/svelte/icons/chart-no-axes-column';
	import CirclePlus from '@lucide/svelte/icons/circle-plus';
	import House from '@lucide/svelte/icons/house';
	import UserRound from '@lucide/svelte/icons/user-round';
	import type { Tab } from './tabs.ts';

	let { tab, active }: { tab: Tab; active: boolean } = $props();
	const outline = {
		home: House,
		calendar: CalendarDays,
		log: CirclePlus,
		insights: ChartNoAxesColumn,
		profile: UserRound
	};
</script>

{#if active}
	<svg
		class="filled"
		width="22"
		height="22"
		viewBox="0 0 24 24"
		fill="currentColor"
		aria-hidden="true"
	>
		{#if tab === 'home'}
			<path d="M2 10a3 3 0 0 1 1.05-2.28l7-6a3 3 0 0 1 3.9 0l7 6A3 3 0 0 1 22 10v9a3 3 0 0 1-3 3h-4v-7.5a1.5 1.5 0 0 0-1.5-1.5h-3A1.5 1.5 0 0 0 9 14.5V22H5a3 3 0 0 1-3-3z" />
		{:else if tab === 'calendar'}
			<rect x="7" y="1" width="2" height="3.5" rx="1" />
			<rect x="15" y="1" width="2" height="3.5" rx="1" />
			<path d="M5 3h14a3 3 0 0 1 3 3v2H2V6a3 3 0 0 1 3-3z" />
			<path
				fill-rule="evenodd"
				d="M2 9.8h20V19a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3zM7.5 12.3a1.2 1.2 0 1 0 0 2.4a1.2 1.2 0 1 0 0-2.4zM12 12.3a1.2 1.2 0 1 0 0 2.4a1.2 1.2 0 1 0 0-2.4zM16.5 12.3a1.2 1.2 0 1 0 0 2.4a1.2 1.2 0 1 0 0-2.4zM7.5 16.6a1.2 1.2 0 1 0 0 2.4a1.2 1.2 0 1 0 0-2.4zM12 16.6a1.2 1.2 0 1 0 0 2.4a1.2 1.2 0 1 0 0-2.4zM16.5 16.6a1.2 1.2 0 1 0 0 2.4a1.2 1.2 0 1 0 0-2.4z"
			/>
		{:else if tab === 'log'}
			<path
				fill-rule="evenodd"
				d="M12 1a11 11 0 1 0 0 22a11 11 0 1 0 0-22zM11 8a1 1 0 0 1 2 0v3h3a1 1 0 0 1 0 2h-3v3a1 1 0 0 1-2 0v-3H8a1 1 0 0 1 0-2h3z"
			/>
		{:else if tab === 'insights'}
			<rect x="3" y="14" width="4" height="8" rx="2" />
			<rect x="10" y="2" width="4" height="20" rx="2" />
			<rect x="17" y="8" width="4" height="14" rx="2" />
		{:else}
			<circle cx="12" cy="7" r="4.8" />
			<path d="M6 22a2.5 2.5 0 0 1-2.5-2.5c0-3.6 3.8-5.7 8.5-5.7s8.5 2.1 8.5 5.7A2.5 2.5 0 0 1 18 22z" />
		{/if}
	</svg>
{:else}
	{@const Icon = outline[tab]}
	<Icon size={22} strokeWidth={2} aria-hidden="true" />
{/if}

<style>
	svg.filled {
		flex: none;
		animation: icon-pop var(--slide);
	}
	@keyframes icon-pop {
		0% { transform: scale(.82); }
		65% { transform: scale(1.06); }
		100% { transform: scale(1); }
	}
</style>
