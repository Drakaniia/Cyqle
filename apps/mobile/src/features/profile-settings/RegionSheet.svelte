<script lang="ts">
	import { untrack } from 'svelte';
	import type { Me } from '#entities/tracking/types.ts';
	import { t } from '#shared/i18n/index.ts';
	import { formatLongDate } from '#shared/lib/dates.ts';
	import { formatTemp } from '#shared/lib/temperature.ts';
	import SettingsForm from '#shared/ui/SettingsForm.svelte';

	let { me, today, signedIn, onSaved, onClose }: {
		me: Me | null;
		today: string;
		signedIn: boolean;
		onSaved?: () => void;
		onClose: () => void;
	} = $props();

	const initial = untrack(() => me);
	const deviceZone = typeof Intl !== 'undefined'
		? Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC'
		: 'UTC';

	const baseLocales: { code: string; label: string }[] = [
		{ code: 'en', label: 'English (Default)' },
		{ code: 'en-US', label: 'English (United States)' },
		{ code: 'en-GB', label: 'English (United Kingdom)' },
		{ code: 'en-CA', label: 'English (Canada)' },
		{ code: 'en-AU', label: 'English (Australia)' },
		{ code: 'en-IE', label: 'English (Ireland)' },
		{ code: 'en-IN', label: 'English (India)' },
		{ code: 'en-NZ', label: 'English (New Zealand)' },
		{ code: 'en-SG', label: 'English (Singapore)' },
		{ code: 'en-ZA', label: 'English (South Africa)' },
		{ code: 'de-DE', label: 'Germany (de-DE)' },
		{ code: 'fr-FR', label: 'France (fr-FR)' },
		{ code: 'es-ES', label: 'Spain (es-ES)' },
		{ code: 'id-ID', label: 'Indonesia (id-ID)' },
		{ code: 'ja-JP', label: 'Japan (ja-JP)' }
	];

	const fallbackZones = [
		'UTC',
		'America/New_York',
		'America/Chicago',
		'America/Denver',
		'America/Los_Angeles',
		'Europe/London',
		'Europe/Berlin',
		'Europe/Paris',
		'Asia/Singapore',
		'Asia/Jakarta',
		'Asia/Tokyo',
		'Australia/Sydney'
	];

	const timezones = $derived.by(() => {
		const supported = typeof Intl !== 'undefined' && 'supportedValuesOf' in Intl
			? Intl.supportedValuesOf('timeZone')
			: fallbackZones;
		const extras = [initial?.timezone, deviceZone, 'UTC'].filter(
			(z): z is string => Boolean(z) && !supported.includes(z!)
		);
		return [...new Set([...extras, ...supported])];
	});

	const localeOptions = $derived.by(() => {
		const current = initial?.locale;
		if (!current || baseLocales.some((item) => item.code === current)) return baseLocales;
		return [{ code: current, label: current }, ...baseLocales];
	});

	let locale = $state(initial?.locale ?? 'en');
	let timezone = $state(initial?.timezone ?? deviceZone);
	const unit = $derived(me?.units.temperature ?? 'c');
	const numberPreview = $derived(
		new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(28.5)
	);
	const datePreview = $derived(formatLongDate(today, locale));
	const tempPreview = $derived(formatTemp(36.65, unit, locale));
	const patch = $derived({ locale, timezone });
</script>

<SettingsForm title={t('profile.region')} {signedIn} {onSaved} {onClose} {patch}>
	<div class="group">
		<span class="label">{t('profile.language')}</span>
		<div class="readonly" aria-label={t('profile.language')}>
			<strong>English</strong>
			<small class="muted">{t('profile.englishNote')}</small>
		</div>
	</div>

	<label class="field">
		{t('profile.format')}
		<select bind:value={locale}>
			{#each localeOptions as item (item.code)}
				<option value={item.code}>{item.label}</option>
			{/each}
		</select>
	</label>

	<dl class="preview" aria-label={t('profile.formatPreview')}>
		<div><dt>{t('profile.previewDate')}</dt><dd>{datePreview}</dd></div>
		<div><dt>{t('profile.previewNumber')}</dt><dd>{numberPreview} days</dd></div>
		<div><dt>{t('profile.previewTemp')}</dt><dd>{tempPreview}</dd></div>
	</dl>

	<div class="group">
		<label class="field">
			{t('profile.timezone')}
			<select bind:value={timezone}>
				{#each timezones as zone (zone)}
					<option value={zone}>{zone.replaceAll('_', ' ')}</option>
				{/each}
			</select>
		</label>
		<button
			type="button"
			class="link align-start"
			disabled={timezone === deviceZone}
			onclick={() => (timezone = deviceZone)}
		>
			{t('profile.useDevice')} ({deviceZone.replaceAll('_', ' ')})
		</button>
		<p class="muted hint">{t('profile.zoneHint')}</p>
	</div>
</SettingsForm>

<style>
	.group { display: grid; gap: 8px; }
	.label { font-weight: 600; }
	.readonly {
		display: grid;
		gap: 2px;
		padding: 12px 15px;
		border-radius: 15px;
		background: var(--surface);
		border: 1px solid var(--line);
	}
	.preview {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 10px;
		margin: 0;
		padding: 12px 14px;
		border-radius: 15px;
		background: var(--surface);
	}
	.preview div { display: grid; gap: 2px; min-width: 0; }
	dt { font-size: .78rem; color: var(--muted); }
	dd { margin: 0; font-size: .92rem; font-weight: 620; font-variant-numeric: tabular-nums; }
	.align-start { justify-self: start; }
	.hint { font-size: .88rem; }
	@media (max-width: 360px) {
		.preview { grid-template-columns: 1fr; }
	}
</style>
