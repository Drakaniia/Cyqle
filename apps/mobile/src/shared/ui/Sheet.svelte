<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	let { title, onClose, children }: { title: string; onClose: () => void; children: Snippet } = $props();
	let backdropPress = false;

	function present(node: HTMLDialogElement) {
		node.showModal();
		return { destroy: () => node.close() };
	}

	function handlePointerDown(event: PointerEvent) {
		backdropPress = event.target === event.currentTarget;
	}

	function handleClick(event: MouseEvent) {
		const shouldClose = backdropPress && event.target === event.currentTarget;
		backdropPress = false;
		if (shouldClose) onClose();
	}
</script>

<dialog
	use:present
	aria-label={title}
	oncancel={onClose}
	onpointerdown={handlePointerDown}
	onpointercancel={() => (backdropPress = false)}
	onclick={handleClick}
>
	<div class="body">
		<header>
			<h2>{title}</h2>
			<button type="button" class="icon-btn" aria-label="Close" onclick={onClose}><X size={20}/></button>
		</header>
		{@render children()}
	</div>
</dialog>

<style>
	:global(html:has(dialog[open])) { overflow: hidden; }
	dialog {
		border: 0; margin: auto auto 0; padding: 0; width: min(500px, 100%); max-width: 100%;
		max-height: none; background: transparent; color: var(--text); overflow: visible;
	}
	dialog::backdrop { background: #28081980; }
	@media (prefers-reduced-motion: no-preference) {
		dialog::backdrop { animation: dim 240ms ease-out; }
	}
	.body {
		animation: rise 320ms var(--ease-out);
		display: flex; flex-direction: column; gap: 18px; background: var(--bg);
		max-height: min(91dvh, calc(100dvh - env(safe-area-inset-top, 0px) - 12px));
		overflow-y: auto; overscroll-behavior: contain; border-radius: 30px 30px 0 0;
		box-shadow: 0 14dvh var(--bg);
		padding: 0 var(--gutter) calc(24px + env(safe-area-inset-bottom, 0px));
		scroll-padding: 88px 0 20px;
	}
	.body > :global(*) { flex-shrink: 0; }
	header { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 20px 0 12px; background: var(--bg); border-bottom: 1px solid var(--line); }
	.icon-btn { background: var(--surface); }
	h2 { font-size: 1.72rem; }
	@keyframes rise { from { transform: translateY(100%); opacity: .65; } }
	@keyframes dim { from { background: transparent; } }
</style>
