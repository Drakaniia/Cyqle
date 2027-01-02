<script lang="ts">
	let {
		size = 40, color = '#ee4772', turn = 0, spread = 1, detailed = false
	}: {
		size?: number; color?: string; turn?: number; spread?: number; detailed?: boolean;
	} = $props();
	const id = $props.id();
</script>

<svg width={size} height={size} viewBox="-160 -160 320 320" aria-hidden="true" style:--petal={color}>
	<defs>
		<linearGradient id="{id}-silk" x1="18%" y1="0" x2="68%" y2="100%">
			<stop stop-color="#fff0db"/>
			<stop offset=".19" stop-color="color-mix(in srgb, var(--petal) 44%, #fff3e6)"/>
			<stop offset=".55" stop-color="var(--petal)"/>
			<stop offset=".88" stop-color="color-mix(in srgb, var(--petal) 35%, #710330)"/>
			<stop offset="1" stop-color="#6b0c29"/>
		</linearGradient>
		<linearGradient id="{id}-fold" x1="0" x2="94%" y1="40%" y2="68%">
			<stop stop-color="#620226" stop-opacity=".42"/>
			<stop offset=".36" stop-color="#fff1e1" stop-opacity=".04"/>
			<stop offset=".84" stop-color="#ffede1" stop-opacity=".55"/>
			<stop offset="1" stop-color="#fff4df" stop-opacity=".94"/>
		</linearGradient>
		<radialGradient id="{id}-pollen" cx="32%" cy="20%" r="83%">
			<stop stop-color="#fff8bf"/>
			<stop offset=".55" stop-color="#ffc45b"/>
			<stop offset="1" stop-color="#db591f"/>
		</radialGradient>
		<g id="{id}-leaf">
			<path d="M 0 0 C -9 -27 -82 -78 -52 -126 C -37 -151 -3 -147 20 -150 C 84 -158 76 -81 0 0" fill="url(#{id}-silk)"/>
			<path d="M 0 0 C 31 -60 -13 -134 20 -150 C 84 -158 76 -81 0 0" fill="url(#{id}-fold)"/>
			{#if detailed}
				<path d="M -56 -115 C -40 -152 -11 -141 23 -150 C -20 -145 -47 -152 -56 -115" fill="#fff4d5" opacity=".72"/>
				{#each Array(12).keys() as j (j)}
					<path d="M 0 -8 Q {j * 4 - 20} -74 {j * 7 - 46} {-116 - Math.sin(j / 4) * 24}" fill="none" stroke="#fff" stroke-width=".65" opacity=".12"/>
				{/each}
			{/if}
		</g>
	</defs>
	{#each [0, 1] as layer (layer)}
		<g class="whorl" style:transform="rotate({layer ? 29 - turn * .6 : turn - 6}deg) scale({layer ? .69 : 1})">
			{#each Array(8).keys() as i (i)}
				<g transform="rotate({45 * i})">
					<use href="#{id}-leaf" style:transform="rotate({(1 - spread) * (layer ? 45 : -32)}deg) scale({spread}, {1 - .04 * (i % 3)})"/>
				</g>
			{/each}
		</g>
	{/each}
	<circle r="23" fill="url(#{id}-pollen)"/>
	{#if detailed}
		{#each Array(36).keys() as i (i)}
			<circle r={i % 3 ? 3.2 : 4} cy={-20 - i % 5 * 2.1} transform="rotate({i * 137.5})" fill="url(#{id}-pollen)"/>
		{/each}
	{/if}
</svg>

<style>
	svg { display: block; overflow: visible; }
	stop { transition: stop-color 420ms ease; }
	.whorl, use { transition: transform 680ms var(--ease-out); }
</style>
