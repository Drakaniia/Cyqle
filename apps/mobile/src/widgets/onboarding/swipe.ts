// Follow horizontal pulls without taking over vertical reading or the length picker.
export function swipe(node: HTMLElement, navigate: (direction: number) => void) {
	let start: { id: number; x: number; y: number; time: number } | undefined;
	let dragging = false;
	let suppressClick = false;

	function down(event: PointerEvent) {
		suppressClick = false;
		if (!event.isPrimary || event.button !== 0 || (window.visualViewport?.scale ?? 1) > 1) return;
		if (event.target instanceof Element && event.target.closest('input, [role=slider]')) return;
		if (event.clientX < 20 || event.clientX > window.innerWidth - 20) return;
		start = { id: event.pointerId, x: event.clientX, y: event.clientY, time: event.timeStamp };
	}

	function move(event: PointerEvent) {
		if (!start || start.id !== event.pointerId) return;
		const dx = event.clientX - start.x;
		const dy = event.clientY - start.y;
		if (!dragging) {
			if (Math.max(Math.abs(dx), Math.abs(dy)) < 9) return;
			if (Math.abs(dx) < Math.abs(dy) * 1.4) return cancel();
			dragging = true;
			suppressClick = true;
			node.setPointerCapture(event.pointerId);
			node.dataset.pulling = '';
		}
		node.style.setProperty('--pull', `${dx}px`);
		node.style.setProperty('--tilt', `${dx / 5}deg`);
	}

	function cancel() {
		start = undefined;
		dragging = false;
		delete node.dataset.pulling;
		node.style.removeProperty('--pull');
		node.style.removeProperty('--tilt');
	}

	function up(event: PointerEvent) {
		if (!start || start.id !== event.pointerId) return;
		const dx = event.clientX - start.x;
		const speed = Math.abs(dx) / Math.max(1, event.timeStamp - start.time);
		if (dragging && (Math.abs(dx) > node.clientWidth * .22 || (Math.abs(dx) > 34 && speed > .48))) {
			navigate(Math.sign(dx) * (document.documentElement.dir === 'rtl' ? 1 : -1));
		}
		cancel();
	}

	function click(event: MouseEvent) {
		if (suppressClick && event.detail) {
			event.preventDefault();
			event.stopPropagation();
		}
	}

	const controller = new AbortController();
	const options = { signal: controller.signal };
	// Prevent momentum scrolling from consuming the first tap after a swipe.
	node.addEventListener('touchmove', (event) => {
		if (dragging && event.touches.length === 1 && event.cancelable) event.preventDefault();
	}, { ...options, passive: false });
	node.addEventListener('pointerdown', down, options);
	node.addEventListener('pointermove', move, options);
	node.addEventListener('pointerup', up, options);
	node.addEventListener('pointercancel', cancel, options);
	node.addEventListener('click', click, { ...options, capture: true });
	return { destroy: () => controller.abort() };
}
