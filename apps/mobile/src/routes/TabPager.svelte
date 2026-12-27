<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { tick, type Snippet } from 'svelte';
	import { tabs, type Tab } from '#widgets/bottom-nav/tabs.ts';
	import { t } from '#shared/i18n/index.ts';

	let { active, onSelect, children }: {
		active: Tab;
		onSelect: (next: Tab) => void;
		children: Snippet<[Tab]>;
	} = $props();

	const mounted = new SvelteSet<Tab>();
	const index = $derived(tabs.indexOf(active));
	const panels = $state<HTMLDivElement[]>([]);
	let drag = $state(0);
	let preview = $state<Tab | undefined>();
	let start: { id: number; x: number; y: number; time: number; tab: Tab } | undefined;
	let swiped = false;

	// Keep visited panels mounted so changing tabs preserves drafts and scroll positions.
	$effect.pre(() => {
		mounted.add(active);
		cancel();
	});

	export function scrollToTop(tab: Tab) {
		panels[tabs.indexOf(tab)]?.scrollTo(0, 0);
	}

	function down(event: PointerEvent) {
		cancel();
		swiped = false;
		if (!event.isPrimary || event.pointerType !== 'touch') return;
		if (window.visualViewport && window.visualViewport.scale > 1) return;
		if (event.clientX < 24 || event.clientX > window.innerWidth - 24) return;
		if (event.target instanceof Element && event.target.closest('input, textarea, select, [contenteditable], [role=slider]')) return;
		start = { id: event.pointerId, x: event.clientX, y: event.clientY, time: event.timeStamp, tab: active };
	}

	function move(event: PointerEvent & { currentTarget: HTMLElement }) {
		if (!start || start.id !== event.pointerId || start.tab !== active) return;
		const dx = event.clientX - start.x;
		const dy = event.clientY - start.y;
		if (!swiped) {
			if (Math.max(Math.abs(dx), Math.abs(dy)) < 10) return;
			if (Math.abs(dx) < Math.abs(dy) * 1.5) return cancel();
			event.currentTarget.setPointerCapture(event.pointerId);
			swiped = true;
		}
		const direction = document.documentElement.dir === 'rtl' ? -1 : 1;
		preview = tabs[index - Math.sign(dx) * direction];
		if (preview && preview !== active) mounted.add(preview);
		drag = preview ? dx : 0;
	}

	function cancel() {
		start = undefined;
		preview = undefined;
		drag = 0;
	}

	function up(event: PointerEvent & { currentTarget: HTMLElement }) {
		if (!start || event.pointerId !== start.id) return;
		const distance = Math.abs(drag);
		const fast = distance >= 36 && distance / Math.max(1, event.timeStamp - start.time) > .45;
		if (preview && (fast || distance > event.currentTarget.clientWidth * .22)) {
			onSelect(preview);
			void tick().then(() => panels[index]?.focus({ preventScroll: true }));
		}
		cancel();
	}

	function preventSwipeClick(event: MouseEvent) {
		if (swiped && event.detail) {
			event.preventDefault();
			event.stopPropagation();
		}
	}

	// A WebView fling can swallow the next tap, even after the slide has settled.
	function preventFling(node: HTMLElement) {
		function touchMove(event: TouchEvent) {
			if (swiped && event.touches.length === 1 && event.cancelable) event.preventDefault();
		}
		node.addEventListener('touchmove', touchMove, { passive: false });
		return { destroy: () => node.removeEventListener('touchmove', touchMove) };
	}
</script>

<main
	use:preventFling
	class:dragging={!!preview}
	onpointerdown={down}
	onpointermove={move}
	onpointerup={up}
	onpointercancel={cancel}
	onclickcapture={preventSwipeClick}
>
	{#each tabs as tab, i (tab)}
		<div
			class="screen panel"
			class:before={i < index}
			class:after={i > index}
			class:visible={tab === active || tab === preview}
			style:--drag={tab === active || tab === preview ? `${drag}px` : '0px'}
			inert={tab !== active}
			tabindex="-1"
			role="region"
			aria-label={t(`nav.${tab}`)}
			bind:this={panels[i]}
		>
			{#if mounted.has(tab)}
				{@render children(tab)}
			{/if}
		</div>
	{/each}
</main>

<style>
	main {
		position: relative;
		max-width: 500px;
		height: 100dvh;
		margin-inline: auto;
		overflow: clip;
	}
	main::after {
		content: '';
		position: absolute;
		inset: auto 0 0;
		height: var(--nav-height);
		background: linear-gradient(transparent, var(--bg) 80%);
		pointer-events: none;
	}
	.panel {
		touch-action: pan-y;
		position: absolute;
		inset: 0;
		background: var(--bg);
		overflow: hidden auto;
		overscroll-behavior: contain;
		padding-bottom: calc(var(--nav-height) + 18px);
		scroll-padding-block: 24px var(--nav-height);
		visibility: hidden;
		--offset: 0%;
	}
	.panel > :global(*) { flex-shrink: 0; }
	.panel.before, :global([dir=rtl]) .panel.after { --offset: -100%; }
	.panel.after, :global([dir=rtl]) .panel.before { --offset: 100%; }
	.panel.visible { visibility: visible; }
	@media (prefers-reduced-motion: no-preference) {
		.panel {
			transform: translateX(calc(var(--offset) + var(--drag)));
			transition: transform var(--slide), visibility var(--slide);
		}
		.dragging .panel { transition: none; }
	}
	@media (prefers-reduced-motion: reduce) {
		.panel[inert] { visibility: hidden; }
	}
</style>
