<script lang="ts">
	import Archive from '@lucide/svelte/icons/archive';
	import Bell from '@lucide/svelte/icons/bell';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Download from '@lucide/svelte/icons/download';
	import Globe from '@lucide/svelte/icons/globe';
	import LogIn from '@lucide/svelte/icons/log-in';
	import LogOut from '@lucide/svelte/icons/log-out';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Moon from '@lucide/svelte/icons/moon';
	import Orbit from '@lucide/svelte/icons/orbit';
	import Pencil from '@lucide/svelte/icons/pencil';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
	import Sun from '@lucide/svelte/icons/sun';
	import UsersRound from '@lucide/svelte/icons/users-round';
	import ProfileAvatar from '#entities/tracking/ProfileAvatar.svelte';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import type { Me } from '#entities/tracking/types.ts';
	import { updater } from '#features/updater/updater.svelte.ts';
	import { t } from '#shared/i18n/index.ts';
	import { regionSummary } from '#shared/i18n/regions.ts';
	import { appearance, type Appearance } from '#shared/lib/appearance.svelte.ts';

	let {
		me,
		signedIn,
		onOpenEdit,
		onOpenMode,
		onOpenReminders,
		onOpenSettings,
		onOpenBackup,
		onOpenRegion,
		onOpenSharing,
		onOpenPrivacy,
		onSignIn,
		onSignOut
	}: {
		me: Me | null;
		signedIn: boolean;
		onOpenEdit: () => void;
		onOpenMode: () => void;
		onOpenReminders: () => void;
		onOpenSettings: () => void;
		onOpenBackup?: () => void;
		onOpenRegion: () => void;
		onOpenSharing: () => void;
		onOpenPrivacy: () => void;
		onSignIn: () => void;
		onSignOut: () => void;
	} = $props();

	const effectiveMe = $derived(trackingStore.data?.me ?? me);
	const profile = $derived(effectiveMe?.profile);
	const locale = $derived(effectiveMe?.locale ?? 'en');
	const mode = $derived(trackingStore.data?.current_mode ?? 'period');
	const unit = $derived(effectiveMe?.units.temperature ?? 'c');
	const cycleHint = $derived(
		effectiveMe?.typical_cycle_length
			? `${new Intl.NumberFormat(locale).format(effectiveMe.typical_cycle_length)} days, °${unit.toUpperCase()}`
			: `${t('settings.automatic', undefined, locale)}, °${unit.toUpperCase()}`
	);
	const regionHint = $derived(regionSummary(locale, effectiveMe?.timezone ?? 'UTC'));
	const title = $derived(
		profile?.display_name || (signedIn ? t('profile.account', undefined, locale) : t('profile.guest', undefined, locale))
	);
	const subtitle = $derived(
		signedIn ? t('profile.signedIn', undefined, locale) : t('profile.local', undefined, locale)
	);

	const appearanceOptions = $derived<{ value: Appearance; label: string; icon: typeof Sun }[]>([
		{ value: 'light', label: t('profile.appearanceLight', undefined, locale), icon: Sun },
		{ value: 'dark', label: t('profile.appearanceDark', undefined, locale), icon: Moon },
		{ value: 'system', label: t('profile.appearanceSystem', undefined, locale), icon: Monitor }
	]);
	const activeAppearance = $derived(
		appearanceOptions.find((option) => option.value === appearance.mode) ?? appearanceOptions[0]
	);

	const groups = $derived([
		{
			label: t('profile.tracking', undefined, locale),
			items: [
				{ icon: Orbit, name: t('mode.title', undefined, locale), hint: t(`mode.${mode}`, undefined, locale), open: onOpenMode, color: 'blush' },
				{ icon: SlidersHorizontal, name: t('profile.settings', undefined, locale), hint: cycleHint, open: onOpenSettings, color: 'ice' },
				{ icon: Bell, name: t('reminders.title', undefined, locale), hint: t('profile.schedules', undefined, locale), open: onOpenReminders, color: 'lilac' }
			]
		},
		{
			label: t('profile.preferences', undefined, locale),
			items: [
				{ icon: Globe, name: t('profile.region', undefined, locale), hint: regionHint, open: onOpenRegion, color: 'ice' },
				{
					icon: UsersRound,
					name: t('profile.sharing', undefined, locale),
					hint: signedIn ? t('profile.invites', undefined, locale) : t('profile.shareGuest', undefined, locale),
					open: onOpenSharing,
					color: 'blush'
				},
				{ icon: ShieldCheck, name: t('profile.privacy', undefined, locale), hint: t(signedIn ? 'profile.controls' : 'profile.guestControls', undefined, locale), open: onOpenPrivacy, color: 'lilac' },
				...(onOpenBackup ? [{ icon: Archive, name: t('profile.backup', undefined, locale), hint: t('profile.backupHint', undefined, locale), open: onOpenBackup, color: 'blush' }] : []),
				{
					icon: Download,
					name: t('update.rowTitle', undefined, locale),
					hint: updater.info?.available
						? t('update.rowAvailable', { version: updater.info.latestVersion }, locale)
						: t('update.rowHint', undefined, locale),
					open: () => void updater.check({ manual: true }),
					color: 'ice'
				}
			]
		}
	]);
</script>

<section class="profile">
	<h1>{t('nav.profile', undefined, locale)}</h1>

	<button type="button" class="account" aria-describedby="profile-identity" onclick={onOpenEdit} aria-label={t('profile.edit', undefined, locale)}>
		<ProfileAvatar avatar={profile?.avatar} photo={profile?.photo} size={64} />
		<div class="identity" id="profile-identity">
			<h2>{title}</h2>
			<p>{subtitle}</p>
		</div>
		<span class="edit-badge" aria-hidden="true"><Pencil size={18} /></span>
	</button>

	{#each groups as group (group.label)}
		<div class="group">
			<h2 class="group-title">{group.label}</h2>
			<div class="rows">
				{#if group.label === t('profile.preferences', undefined, locale)}
					<div class="row appearance-row">
						<span class="icon" style:background="var(--lilac)">
							<activeAppearance.icon size={20} aria-hidden="true" />
						</span>
						<span class="copy">
							<strong>{t('profile.appearance', undefined, locale)}</strong>
							<small>{activeAppearance.label}</small>
						</span>
						<div class="theme-segment" role="radiogroup" aria-label={t('profile.appearance', undefined, locale)}>
							{#each appearanceOptions as option (option.value)}
								<button
									type="button"
									class="theme-option"
									class:active={appearance.mode === option.value}
									role="radio"
									aria-checked={appearance.mode === option.value}
									onclick={() => appearance.set(option.value)}
								>
									<option.icon size={16} aria-hidden="true" />
									<span>{option.label}</span>
								</button>
							{/each}
						</div>
					</div>
				{/if}
				{#each group.items as item (item.name)}
					<button type="button" class="row" onclick={item.open}>
						<span class="icon" style:background="var(--{item.color})"><item.icon size={20} aria-hidden="true" /></span>
						<span class="copy"><strong>{item.name}</strong><small>{item.hint}</small></span>
						<ChevronRight size={19} aria-hidden="true" />
					</button>
				{/each}
			</div>
		</div>
	{/each}

	{#if signedIn}
		<button type="button" class="link action" onclick={onSignOut}><LogOut size={18} aria-hidden="true" />{t('home.signOut', undefined, locale)}</button>
	{:else}
		<button type="button" class="btn primary action" onclick={onSignIn}><LogIn size={18} aria-hidden="true" />{t('common.signIn', undefined, locale)}</button>
	{/if}
</section>

<style>
	.profile { display: grid; gap: 20px; }
	h1 { margin-top: 6px; }
	.account {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		gap: 14px;
		width: 100%;
		text-align: start;
		background: linear-gradient(115deg, var(--blush), var(--lilac));
		border-radius: 26px;
		padding: 18px;
		transition: transform 120ms var(--ease-out), background-color 140ms var(--ease-out);
	}
	.account:active { transform: scale(.985); }
	.identity { min-width: 0; }
	.identity h2 { font-size: 1.5rem; overflow-wrap: anywhere; }
	.identity p, .copy small {
		display: block;
		font-size: .88rem;
		color: var(--muted);
	}
	.edit-badge {
		width: 40px;
		height: 40px;
		display: grid;
		place-items: center;
		border-radius: 50%;
		background: var(--bg);
		color: var(--text);
	}
	.group { display: grid; gap: 8px; }
	.group-title {
		font-size: 1.28rem;
		font-weight: 490;
		padding-inline: 4px;
	}
	.rows {
		display: grid;
		border-radius: 22px;
		background: var(--paper);
		border: 1px solid var(--line);
		overflow: hidden;
	}
	.row {
		display: grid;
		align-items: center;
		grid-template-columns: auto minmax(0, 1fr) auto;
		text-align: start;
		gap: 14px;
		min-height: 68px;
		padding: 12px 14px;
		border-bottom: 1px solid var(--line);
		transition: background-color 120ms var(--ease-out);
	}
	.row:focus-visible { outline-offset: -4px; }
	.row:last-child { border-bottom: 0; }
	.row:active { background: color-mix(in srgb, var(--line) 65%, var(--surface)); }
	.appearance-row {
		grid-template-columns: auto minmax(0, 1fr);
		row-gap: 12px;
	}
	.appearance-row:active { background: transparent; }
	.theme-segment {
		grid-column: 1 / -1;
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 4px;
		padding: 4px;
		border-radius: 16px;
		background: var(--bg);
	}
	.theme-option {
		min-height: 44px;
		border-radius: 12px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		font-size: .92rem;
		font-weight: 600;
		color: var(--muted);
		transition: background-color 140ms var(--ease-out), color 140ms var(--ease-out);
	}
	.theme-option.active {
		background: var(--accent);
		color: var(--accent-text);
		animation: pop 300ms var(--spring);
	}
	.theme-option:focus-visible { outline-offset: -2px; }
	.copy { min-width: 0; }
	.copy small { overflow-wrap: anywhere; }
	.icon {
		width: 42px;
		height: 42px;
		display: grid;
		place-items: center;
		border-radius: 50%;
	}
	:global([dir=rtl]) .row > :global(svg) { transform: scaleX(-1); }
	strong { font-weight: 560; font-size: 1rem; display: block; }
	.action { margin-top: 4px; }
</style>
