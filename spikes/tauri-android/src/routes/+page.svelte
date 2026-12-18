<script lang="ts">
	// Throwaway G2 spike screen (roadmap Epic 1.2). Each button exercises one capability on device;
	// results go to the log so they can be copied into the spike write-up.
	import { invoke } from '@tauri-apps/api/core';
	import { authenticate, checkStatus } from '@tauri-apps/plugin-biometric';
	import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';
	import {
		isPermissionGranted,
		requestPermission,
		sendNotification,
		Schedule
	} from '@tauri-apps/plugin-notification';
	import { onMount } from 'svelte';

	type EngineCheck = { prediction: unknown; matches_golden: boolean };

	let engine = $state<EngineCheck | null>(null);
	let log = $state<string[]>([]);

	function note(line: string) {
		log.unshift(`${new Date().toLocaleTimeString()}  ${line}`);
	}

	async function attempt(label: string, run: () => Promise<string>) {
		try {
			note(`${label}: ${await run()}`);
		} catch (e) {
			note(`${label} FAILED: ${e}`);
		}
	}

	onMount(() => {
		attempt('engine', async () => {
			engine = await invoke<EngineCheck>('predict_fixture');
			return engine.matches_golden ? 'matches golden fixture' : 'MISMATCH vs golden fixture';
		});
		attempt('deep link at launch', async () => JSON.stringify(await getCurrent()));
		onOpenUrl((urls) => note(`deep link opened: ${urls.join(', ')}`));
	});

	const biometric = () =>
		attempt('biometric', async () => {
			const status = await checkStatus();
			if (!status.isAvailable) return `unavailable: ${JSON.stringify(status)}`;
			await authenticate('Unlock the spike', { allowDeviceCredential: true });
			return `authenticated (type ${status.biometryType})`;
		});

	const notifyLater = () =>
		attempt('local notification', async () => {
			let granted = await isPermissionGranted();
			if (!granted) granted = (await requestPermission()) === 'granted';
			if (!granted) return 'permission denied';
			sendNotification({
				title: 'Spike reminder',
				body: 'Scheduled 60 s ago',
				schedule: Schedule.at(new Date(Date.now() + 60_000), false, true)
			});
			return 'scheduled for +60 s. Lock the phone and wait.';
		});
</script>

<main>
	<h1>Cyqle spike</h1>

	<section aria-labelledby="engine-h">
		<h2 id="engine-h">Engine on device</h2>
		{#if engine}
			<p class:ok={engine.matches_golden} class:bad={!engine.matches_golden}>
				{engine.matches_golden ? 'Matches the golden fixture' : 'Does not match the golden fixture'}
			</p>
			<details>
				<summary>Prediction</summary>
				<pre>{JSON.stringify(engine.prediction, null, 2)}</pre>
			</details>
		{:else}
			<p>Running predict()…</p>
		{/if}
	</section>

	<section aria-labelledby="caps-h">
		<h2 id="caps-h">Official plugins</h2>
		<button onclick={biometric}>Biometric prompt</button>
		<button onclick={notifyLater}>Local notification in 60 s</button>
		<p class="hint">Deep link: <code>adb shell am start -d "cyqle://invite/abc"</code></p>
	</section>

	<section aria-labelledby="log-h">
		<h2 id="log-h">Log</h2>
		<ol class="log">
			{#each log as line, i (i)}
				<li>{line}</li>
			{/each}
		</ol>
	</section>
</main>

<style>
	:global(html) {
		color-scheme: light dark;
		font: 100%/1.5 system-ui, sans-serif;
		-webkit-tap-highlight-color: transparent;
		-webkit-text-size-adjust: 100%;
		overscroll-behavior: none;
	}
	:global(body) {
		margin: 0;
	}
	main {
		padding: calc(1rem + env(safe-area-inset-top, 0px)) 1rem
			calc(1rem + env(safe-area-inset-bottom, 0px));
		max-width: 40rem;
		margin: 0 auto;
	}
	h1 {
		font-size: 1.75rem;
		line-height: 1.1;
		letter-spacing: -0.02em;
		margin: 0 0 1rem;
	}
	h2 {
		font-size: 1rem;
		margin: 1.5rem 0 0.5rem;
	}
	button {
		display: block;
		width: 100%;
		min-height: 48px;
		margin-bottom: 0.5rem;
		font: inherit;
		font-size: 1rem;
		border: 1px solid color-mix(in srgb, currentColor 25%, transparent);
		border-radius: 12px;
		background: color-mix(in srgb, currentColor 6%, transparent);
		color: inherit;
		touch-action: manipulation;
		user-select: none;
		-webkit-user-select: none;
		transition: transform 120ms cubic-bezier(0.23, 1, 0.32, 1);
	}
	button:active {
		transform: scale(0.97);
	}
	.ok::before {
		content: '✓ ';
	}
	.bad::before {
		content: '✗ ';
	}
	.ok {
		color: light-dark(#1a7f37, #4ac26b);
	}
	.bad {
		color: light-dark(#c0362c, #ff7b72);
	}
	.hint {
		font-size: 0.875rem;
		opacity: 0.8;
	}
	pre,
	.log {
		font: 0.8125rem/1.4 ui-monospace, monospace;
		overflow-x: auto;
	}
	.log {
		padding-left: 1.25rem;
	}
	@media (prefers-reduced-motion: reduce) {
		button {
			transition: none;
		}
	}
</style>
