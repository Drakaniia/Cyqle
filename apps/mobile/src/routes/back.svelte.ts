import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { isTauri } from '@tauri-apps/api/core';

export interface BackTarget {
	canGoBack(): boolean;
	back(): void;
}

export function useBack(getTarget: () => BackTarget | undefined) {
	const enabled = $derived(getTarget()?.canGoBack() ?? false);
	const back = () => getTarget()?.back();

	// Browser previews need one history entry. Keep tab history and health data in memory.
	let armed = $state(false);
	$effect(() => {
		if (isTauri() || enabled === armed) return;
		armed = enabled;
		if (enabled) void goto(resolve('/'), { shallow: true });
		else history.back();
	});

	onMount(() => {
		function pop() {
			if (!armed) return;
			armed = false;
			back();
		}
		function handleBack(event: Event) {
			if (event.defaultPrevented || !enabled) return;
			event.preventDefault();
			back();
		}
		function escape(event: KeyboardEvent) {
			if (event.key === 'Escape') handleBack(event);
		}
		window.addEventListener('cyqle-back', handleBack);
		window.addEventListener('popstate', pop);
		window.addEventListener('keydown', escape);
		return () => {
			window.removeEventListener('cyqle-back', handleBack);
			window.removeEventListener('popstate', pop);
			window.removeEventListener('keydown', escape);
		};
	});
}
