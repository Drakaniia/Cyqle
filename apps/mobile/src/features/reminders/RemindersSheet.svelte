<script lang="ts">
	import Sheet from '#shared/ui/Sheet.svelte';
	import { core, errorText } from '#shared/api/core.ts';
	import { t, type MessageKey } from '#shared/i18n/index.ts';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Reminder, ReminderPutItem, ReminderType } from '#entities/tracking/types.ts';

	let {
		open,
		signedIn,
		today,
		locale = 'en',
		onClose
	}: {
		open: boolean;
		signedIn: boolean;
		today: string;
		locale?: string;
		onClose: () => void;
	} = $props();

	const offline = $derived(signedIn && trackingStore.offline);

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
		if (offline || busy) return;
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

{#if open}
	<Sheet title={t('reminders.title', undefined, locale)} {onClose}>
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

		{#if !signedIn}
			<p class="muted hint">{t('reminders.guestHint', undefined, locale)}</p>
		{:else if offline}
			<p class="muted hint">{t('reminders.offlineHint', undefined, locale)}</p>
		{/if}

		{#if loading}
			<p class="muted" role="status">{t('home.loading', undefined, locale)}</p>
		{:else}
			<label class="discreet-row">
				<input
					type="checkbox"
					bind:checked={discreet}
					disabled={offline}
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
								disabled={offline}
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
										disabled={offline}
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
											disabled={offline}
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
											disabled={offline}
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
				disabled={busy || offline}
				onclick={save}
			>
				{busy ? t('reminders.saving', undefined, locale) : t('reminders.save', undefined, locale)}
			</button>
		{/if}
	</Sheet>
{/if}

<style>
	.consent-card {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 14px 16px;
		border-radius: var(--radius);
		background: var(--lilac);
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
		border-radius: 16px;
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
		border-radius: 16px;
		background: var(--surface);
	}
	.toggle-row {
		display: flex;
		align-items: center;
		gap: 10px;
		min-height: 44px;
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
		border: 1px solid var(--line);
		background: var(--bg);
		color: var(--text);
		font: inherit;
	}
</style>
