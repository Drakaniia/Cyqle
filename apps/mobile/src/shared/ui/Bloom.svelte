<script lang="ts">
	let { size = 40, color = '#ff91b7' }: { size?: number; color?: string } = $props();
</script>

<svg width={size} height={size} viewBox="-52 -52 104 104" fill={color} aria-hidden="true">
	<g transform="rotate(-12)">
		{#each Array(8).keys() as i (i)}
			<ellipse cy="-27" rx="15" ry="23" transform="rotate({i * 45})" />
		{/each}
		<circle r="24" fill="#ffe481" />
		<g fill="#2b2133">
			<ellipse cx="-8" cy="-4" rx="2.1" ry="4" />
			<ellipse cx="8" cy="-4" rx="2.1" ry="4" />
			<path d="M-8 5 Q0 15 8 5" fill="none" stroke="#2b2133" stroke-width="2.6" stroke-linecap="round"/>
		</g>
	</g>
</svg>
