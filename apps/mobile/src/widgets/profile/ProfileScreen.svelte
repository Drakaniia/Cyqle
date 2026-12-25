<script lang="ts">
	import LogIn from '@lucide/svelte/icons/log-in';
	import LogOut from '@lucide/svelte/icons/log-out';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Bell from '@lucide/svelte/icons/bell';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import UsersRound from '@lucide/svelte/icons/users-round';
	import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
	import Orbit from '@lucide/svelte/icons/orbit';
	import { trackingStore } from '#entities/tracking/model.svelte.ts';
	import { t } from '#shared/i18n/index.ts';
	import Bloom from '#shared/ui/Bloom.svelte';

	let { signedIn, onOpenMode, onOpenReminders, onOpenSettings, onOpenSharing, onOpenPrivacy, onSignIn, onSignOut }: {
		signedIn: boolean;
		onOpenMode: () => void;
		onOpenReminders: () => void;
		onOpenSettings: () => void;
		onOpenSharing: () => void;
		onOpenPrivacy: () => void;
		onSignIn: () => void;
		onSignOut: () => void;
	} = $props();

	const mode = $derived(trackingStore.data?.current_mode ?? 'period');
	const sections = $derived([
		{ icon: Orbit, name: t('mode.title'), hint: t(`mode.${mode}`), open: onOpenMode, color: 'blush' },
		{ icon: SlidersHorizontal, name: t('profile.settings'), hint: t('profile.units'), open: onOpenSettings, color: 'ice' },
		{ icon: Bell, name: t('reminders.title'), hint: t('profile.schedules'), open: onOpenReminders, color: 'lilac' },
		{ icon: UsersRound, name: t('profile.sharing'), hint: t('profile.invites'), open: onOpenSharing, color: 'blush' },
		{ icon: ShieldCheck, name: t('profile.privacy'), hint: t('profile.controls'), open: onOpenPrivacy, color: 'ice' }
	]);
</script>

<section class="profile">
	<h1>{t('nav.profile')}</h1>
	<div class="account">
		<Bloom size={64} color="#b5a7ff"/>
		<div><h2>{signedIn ? t('profile.account') : t('profile.guest')}</h2>
			<p>{signedIn ? t('profile.signedIn') : t('profile.sync')}</p>
		</div>
	</div>
	{#each sections as item (item.name)}
		<button class="row" onclick={item.open}>
			<span class="icon" style:background="var(--{item.color})"><item.icon size={22}/></span>
			<span><strong>{item.name}</strong><small>{item.hint}</small></span>
			<ChevronRight size={19}/>
		</button>
	{/each}
	{#if signedIn}
		<button class="link" onclick={onSignOut}><LogOut size={18}/>{t('home.signOut')}</button>
	{:else}
		<button class="btn primary" onclick={onSignIn}><LogIn size={18}/>{t('common.signIn')}</button>
	{/if}
</section>

<style>
	.profile { display: grid; }
	h1 { margin: 6px 0 22px; }
	.account { display: flex; align-items: center; gap: 14px; background: var(--lilac); border-radius: 26px; padding: 20px; margin-bottom: 12px; }
	.account p, small { font-size: .9rem; color: var(--muted); display: block; }
	.row { display: grid; align-items: center; grid-template-columns: auto 1fr auto; text-align: start; gap: 14px; padding-block: 16px; border-bottom: 1px solid var(--line); }
	.icon { width: 44px; height: 44px; display: grid; place-items: center; border-radius: 50%; }
	:global([dir=rtl]) .row > :global(svg) { transform: scaleX(-1); }
	strong { font-weight: 630; font-size: 1.08rem; }
	.btn, .link { margin-top: 24px; }
</style>
