<script lang="ts">
	import { core, errorText } from '#shared/api/core.ts';
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Reminder, ReminderPutItem, ReminderType } from '#entities/tracking/types.ts';

	let {
		open,
		today,
		locale = 'en',
		onClose
	}: {
		open: boolean;
		today: string;
		locale?: string;
		onClose: () => void;
	} = $props();

	interface DraftRow {
		id: string | null;
		type: ReminderType;
		enabled: boolean;
		time: string;
		daysBefore: number;
		date: string;
	}

	const allTypes: { type: ReminderType; defaultTime: string; defaultLead: number }[] = [
		{ type: 'period_approaching', defaultTime: '09:00', defaultLead: 2 },
		{ type: 'fertile_window', defaultTime: '09:00', defaultLead: 0 },
		{ type: 'ovulation', defaultTime: '09:00', defaultLead: 0 },
		{ type: 'log_bbt', defaultTime: '07:00', defaultLead: 0 },
		{ type: 'log_symptoms', defaultTime: '20:00', defaultLead: 0 },
		{ type: 'custom_daily', defaultTime: '09:00', defaultLead: 0 },
		{ type: 'birth_control', defaultTime: '08:00', defaultLead: 0 },
		{ type: 'appointment', defaultTime: '09:00', defaultLead: 0 }
	];

	let rows = $state<DraftRow[]>([]);
	let discreet = $state(false);
	let permissionGranted = $state(true);
	let deniedOnce = $state(false);
	let loading = $state(false);
	let busy = $state(false);
	let err = $state<string | null>(null);

	function buildRows(existing: Reminder[]): DraftRow[] {
		return allTypes.map((spec) => {
			const hit = existing.find((item) => item.type === spec.type);
			return {
				id: hit?.id ?? null,
				type: spec.type,
				enabled: hit?.enabled ?? false,
				time: hit?.schedule.time ?? spec.defaultTime,
				daysBefore: hit?.schedule.days_before ?? spec.defaultLead,
				date: hit?.schedule.date ?? today
			};
		});
	}

	$effect(() => {
		if (open) {
			err = null;
			deniedOnce = false;
			loading = true;
			void core
				.getReminders()
				.then((settings) => {
					rows = buildRows(settings.reminders);
					discreet = settings.discreetNotifications;
					permissionGranted = settings.permissionGranted;
				})
				.catch((e) => {
					err = errorText(e);
				})
				.finally(() => {
					loading = false;
				});
		}
	});

	function handleKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.preventDefault();
			onClose();
		}
	}

	async function askPermission() {
		err = null;
		try {
			const granted = await core.requestNotificationPermission();
			permissionGranted = granted;
			if (!granted) deniedOnce = true;
		} catch (e) {
			err = errorText(e);
		}
	}

	async function save() {
		if (trackingStore.offline || busy) return;
		err = null;
		busy = true;
		try {
			const items: ReminderPutItem[] = rows
				.filter((r) => r.enabled || r.id !== null)
				.map((r) => ({
					id: r.id,
					type: r.type,
					enabled: r.enabled,
					discreet_text: discreet,
					schedule: {
						time: r.time || '09:00',
						...(r.type === 'period_approaching' ||
						r.type === 'fertile_window' ||
						r.type === 'ovulation'
							? { days_before: r.daysBefore }
							: {}),
						...(r.type === 'appointment' ? { date: r.date || today } : {})
					}
				}));
			await core.saveReminders(items, discreet);
			await trackingStore.loadCache();
			onClose();
		} catch (e) {
			err = errorText(e);
		} finally {
			busy = false;
		}
	}

	function typeKey(kind: ReminderType): MessageKey {
		return `reminders.type.${kind}` as MessageKey;
	}

	function hasLeadDays(kind: ReminderType): boolean {
		return kind === 'period_approaching' || kind === 'fertile_window' || kind === 'ovulation';
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
	<div class="backdrop" role="presentation" onclick={onClose}>
		<div
			class="sheet"
			role="dialog"
			aria-modal="true"
			aria-labelledby="reminders-title"
			tabindex="-1"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.stopPropagation()}
		>
			<header class="sheet-head">
				<h2 id="reminders-title">{t('reminders.title', undefined, locale)}</h2>
				<button type="button" class="close-btn" onclick={onClose}>
					{t('settings.close', undefined, locale)}
				</button>
			</header>

			{#if !permissionGranted}
				<article class="consent-card" role="region" aria-label={t('reminders.consentTitle', undefined, locale)}>
					<h3>{t('reminders.consentTitle', undefined, locale)}</h3>
					<p class="hint">{t('reminders.consentBody', undefined, locale)}</p>
					{#if deniedOnce}
						<p class="muted hint">{t('reminders.consentDenied', undefined, locale)}</p>
					{/if}
					<button type="button" class="btn primary" onclick={askPermission}>
						{t('reminders.consentAction', undefined, locale)}
					</button>
				</article>
			{/if}

			{#if trackingStore.offline}
				<p class="muted hint">{t('reminders.offlineHint', undefined, locale)}</p>
			{/if}

			{#if loading}
				<p class="muted" role="status">{t('home.loading', undefined, locale)}</p>
			{:else}
				<label class="discreet-row">
					<input
						type="checkbox"
						bind:checked={discreet}
						disabled={trackingStore.offline}
					/>
					<span>
						<strong>{t('reminders.discreet', undefined, locale)}</strong>
						<span class="muted block-hint">{t('reminders.discreetHint', undefined, locale)}</span>
					</span>
				</label>

				<ul class="list">
					{#each rows as row (row.type)}
						<li class="rem-item">
							<label class="toggle-row">
								<input
									type="checkbox"
									bind:checked={row.enabled}
									disabled={trackingStore.offline}
								/>
								<span class="rem-name">{t(typeKey(row.type), undefined, locale)}</span>
							</label>

							{#if row.enabled}
								<div class="controls">
									<label class="ctrl">
										<span class="ctrl-label">{t('reminders.time', undefined, locale)}</span>
										<input
											type="time"
											class="input"
											bind:value={row.time}
											disabled={trackingStore.offline}
										/>
									</label>

									{#if hasLeadDays(row.type)}
										<label class="ctrl">
											<span class="ctrl-label">{t('reminders.daysBefore', undefined, locale)}</span>
											<input
												type="number"
												class="input"
												min={0}
												max={7}
												bind:value={row.daysBefore}
												disabled={trackingStore.offline}
											/>
										</label>
									{/if}

									{#if row.type === 'appointment'}
										<label class="ctrl">
											<span class="ctrl-label">
												{t('reminders.appointmentDate', undefined, locale)}
											</span>
											<input
												type="date"
												class="input"
												min={today}
												bind:value={row.date}
												disabled={trackingStore.offline}
											/>
										</label>
									{/if}
								</div>
							{/if}
						</li>
					{/each}
				</ul>

				{#if err}
					<p class="error" role="alert">{err}</p>
				{/if}

				<button
					type="button"
					class="btn primary"
					disabled={busy || trackingStore.offline}
					onclick={save}
				>
					{busy ? t('reminders.saving', undefined, locale) : t('reminders.save', undefined, locale)}
				</button>
			{/if}
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(14, 14, 17, 0.56);
		display: flex;
		align-items: flex-end;
		justify-content: center;
		z-index: 40;
		padding: 16px;
	}
	.sheet {
		width: 100%;
		max-width: 480px;
		max-height: 88dvh;
		overflow-y: auto;
		background: var(--bg);
		color: var(--text);
		border-radius: 20px;
		padding: 20px;
		display: flex;
		flex-direction: column;
		gap: 14px;
		box-shadow: 0 12px 36px rgba(0, 0, 0, 0.25);
	}
	.sheet-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	h2,
	h3 {
		margin: 0;
	}
	h2 {
		font-size: 1.2rem;
	}
	h3 {
		font-size: 1rem;
	}
	.close-btn {
		min-height: 44px;
		padding: 8px 14px;
		border-radius: 12px;
		border: 1px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: transparent;
		color: var(--text);
		font-weight: 600;
		cursor: pointer;
	}
	.consent-card {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 14px 16px;
		border-radius: var(--radius);
		background: var(--surface);
		border: 1.5px solid var(--accent);
	}
	.hint {
		margin: 0;
		font-size: 0.88rem;
		line-height: 1.4;
	}
	.block-hint {
		display: block;
		font-size: 0.84rem;
		font-weight: 400;
	}
	.discreet-row {
		display: flex;
		align-items: flex-start;
		gap: 10px;
		padding: 12px;
		border-radius: 12px;
		background: var(--surface);
		cursor: pointer;
	}
	.discreet-row input,
	.toggle-row input {
		width: 20px;
		height: 20px;
		margin-top: 2px;
	}
	.list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.rem-item {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 14px;
		border-radius: 12px;
		background: var(--surface);
	}
	.toggle-row {
		display: flex;
		align-items: center;
		gap: 10px;
		min-height: 40px;
		cursor: pointer;
	}
	.rem-name {
		font-weight: 600;
		font-size: 0.94rem;
	}
	.controls {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
		gap: 10px;
	}
	.ctrl {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.ctrl-label {
		font-size: 0.82rem;
		color: var(--muted);
		font-weight: 600;
	}
	.input {
		min-height: 44px;
		padding: 0 10px;
		border-radius: 10px;
		border: 1.5px solid color-mix(in srgb, var(--muted) 35%, transparent);
		background: var(--bg);
		color: var(--text);
		font: inherit;
	}
</style>
