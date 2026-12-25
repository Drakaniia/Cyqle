<script lang="ts">
	import { t } from '#shared/i18n/index.ts';
	import { formatLongDate } from '#shared/lib/dates.ts';
	import type { Profile } from '#entities/tracking/types.ts';
	import ProfileAvatar from '#entities/tracking/ProfileAvatar.svelte';
	import SettingsForm from '#shared/ui/SettingsForm.svelte';

	let { guest, account, locale = 'en', onSaved, onClose }: {
		guest: Profile;
		account?: Profile;
		locale?: string;
		onSaved?: () => void;
		onClose: () => void;
	} = $props();
</script>

<SettingsForm primary={false} title={t('profile.transferTitle')} submitLabel={t('profile.transfer')} patch={{ profile: guest }} signedIn {onSaved} {onClose}>
	<p class="muted">{t('profile.transferHint')}</p>
	<div class="profiles">
		{#each [account, guest] as profile, i (i)}
			<div class="card">
				<ProfileAvatar avatar={profile?.avatar} photo={profile?.photo} />
				<strong>{i ? t('profile.guest') : t('profile.account')}</strong>
				{#if profile?.display_name}<span>{profile.display_name}</span>{/if}
				{#if profile?.birth_date}
					<small class="muted">{formatLongDate(profile.birth_date, locale)}</small>
				{/if}
			</div>
		{/each}
	</div>
	<button class="btn primary" type="button" onclick={onClose}>{t('profile.keep')}</button>
</SettingsForm>

<style>
	.profiles { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
	.card {
		display: grid;
		align-content: start;
		justify-items: center;
		gap: 6px;
		padding: 14px 10px;
		border-radius: 18px;
		background: var(--surface);
		text-align: center;
	}
	small { font-size: .84rem; }
</style>
