<script lang="ts">
	import Bloom from '#shared/ui/Bloom.svelte';
</script>

<div class="art" aria-hidden="true">
	<svg viewBox="0 0 340 310" fill="none">
		<circle cx="170" cy="155" r="133" stroke="var(--surface)" stroke-width="26"/>
		<g transform="rotate(-75 170 155)" stroke-width="26" stroke-linecap="round">
			<circle cx="170" cy="155" r="133" stroke="var(--rose)" stroke-dasharray="129 900"/>
			<circle cx="170" cy="155" r="133" stroke="var(--sky)" stroke-dasharray="166 900" stroke-dashoffset="-322"/>
			<circle cx="170" cy="155" r="133" stroke="var(--violet)" stroke-dasharray="88 900" stroke-dashoffset="-635"/>
		</g>
		<circle cx="170" cy="155" r="108" stroke="var(--muted)" stroke-opacity=".38" stroke-width="3" stroke-linecap="round" stroke-dasharray=".1 16.06"/>
		<path d="M51 200C8 226 5 262 83 252C182 239 351 123 334 79Q328 66 292 72" stroke="var(--text)" stroke-width="2.5" stroke-linecap="round"/>
		<path d="M52 37Q54 60 77 62Q54 64 52 87Q50 64 27 62Q50 60 52 37" fill="var(--butter)" stroke="#302538" stroke-width="2" />
		<path d="M290 207Q292 223 308 225Q292 227 290 243Q288 227 272 225Q288 223 290 207" fill="var(--text)"/>
		<circle cx="278" cy="115" r="10" fill="#8ce0bc" stroke="#302538" stroke-width="2"/>
		<circle cx="94" cy="250" r="7" fill="var(--butter)" stroke="#302538" stroke-width="2"/>
		<circle cx="204" cy="26" r="13" stroke="var(--bg)" stroke-width="4" fill="var(--rose)" />
	</svg>
	<div class="flower bloom"><Bloom size={192}/></div>
</div>

<style>
	.art { position: relative; width: min(100%, 40dvh, 352px); margin: auto; }
	svg { width: 100%; display: block; }
	.flower { position: absolute; inset: 17% 20%; display: grid; place-items: center; }
	.flower :global(svg) { width: 100%; height: 100%; }
</style>
