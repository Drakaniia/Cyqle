<script lang="ts">
	import { untrack } from 'svelte';
	import Camera from '@lucide/svelte/icons/camera';
	import ProfileAvatar from '#entities/tracking/ProfileAvatar.svelte';
	import type { Avatar, Profile } from '#entities/tracking/types.ts';
	import { core, errorText } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import SettingsForm from '#shared/ui/SettingsForm.svelte';
	import { profilePhoto } from './photo.ts';

	let { profile, today, signedIn, onSaved, onClose }: {
		profile?: Profile;
		today: string;
		signedIn: boolean;
		onSaved?: () => void;
		onClose: () => void;
	} = $props();

	const initial = untrack(() => profile);
	const flowers: Avatar[] = ['lavender', 'rose', 'mint', 'sky'];
	let name = $state(initial?.display_name ?? '');
	let birthday = $state(initial?.birth_date ?? '');
	let avatar = $state<Avatar>(initial?.avatar ?? 'lavender');
	let photo = $state(initial?.photo ?? null);
	let fileInput: HTMLInputElement;
	let reading = $state(false);
	let failed = $state<string | null>(null);
	let googleReady = $state(false);

	$effect(() => {
		if (!signedIn) return;
		void core.googlePhotoAvailable().then((ready) => (googleReady = ready), () => {});
	});

	const patch = $derived({ profile: {
		display_name: name.trim() || null,
		birth_date: birthday || null,
		avatar, photo
	} });

	async function selectPhoto() {
		const file = fileInput.files?.[0];
		if (!file) return;
		fileInput.value = '';
		reading = true;
		failed = null;
		try {
			photo = await profilePhoto(file);
		} catch {
			failed = t('profile.photoError');
		} finally {
			reading = false;
		}
	}

	async function useGooglePhoto() {
		reading = true;
		failed = null;
		try {
			const google = await core.googlePhoto();
			if (!google) throw new Error('No Google photo');
			const bytes = Uint8Array.from(atob(google.data), (char) => char.charCodeAt(0));
			photo = await profilePhoto(new Blob([bytes], { type: google.mime }));
		} catch (e) {
			failed = errorText(e) ?? t('profile.googlePhotoError');
		} finally {
			reading = false;
		}
	}

	function chooseFlower(color: Avatar) {
		avatar = color;
		photo = null;
		failed = null;
	}
</script>

<SettingsForm title={t('profile.edit')} submitLabel={t('profile.save')} {signedIn} {onSaved} {onClose} {patch} disabled={reading}>
	<div class="picture">
		<ProfileAvatar {avatar} {photo} size={86}/>
		<input hidden type="file" accept="image/jpeg,image/png,image/webp" bind:this={fileInput} onchange={selectPhoto}/>
		<div class="actions">
			<button class="link" type="button" disabled={reading} onclick={() => fileInput.click()}>
				<Camera size={18}/>{photo ? t('profile.changePhoto') : t('profile.choosePhoto')}
			</button>
			{#if googleReady}
				<button type="button" class="link" disabled={reading} onclick={useGooglePhoto}>
					{t('profile.useGooglePhoto')}
				</button>
			{/if}
			{#if photo}
				<button type="button" class="link remove" disabled={reading} onclick={() => chooseFlower(avatar)}>
					{t('profile.removePhoto')}
				</button>
			{/if}
		</div>
		{#if reading}
			<p class="muted" role="status">{t('profile.photoLoading')}</p>
		{:else if failed}
			<p class="error" role="alert">{failed}</p>
		{/if}
		<div role="group" aria-label={t('profile.avatar')} class="flowers">
			{#each flowers as color (color)}
				<button type="button" aria-pressed={!photo && color === avatar} aria-label={color + ' flower'}
					disabled={reading} onclick={() => chooseFlower(color)}>
					<ProfileAvatar avatar={color} size={38}/>
				</button>
			{/each}
		</div>
	</div>
	<label class="field">
		{t('profile.name')}
		<input autocomplete="nickname" maxlength="60" placeholder={t('profile.optional')} bind:value={name}/>
	</label>
	<div class="field">
		<label for="birth-date">{t('profile.birthday')} ({t('profile.optional').toLowerCase()})</label>
		<input id="birth-date" type="date" min="1900-01-01" max={today} bind:value={birthday}/>
		{#if birthday}
			<button type="button" class="link clear" onclick={() => birthday = ''}>{t('profile.clearBirthday')}</button>
		{/if}
	</div>
	<p class="muted">{signedIn ? t('profile.accountHint') : t('profile.guestHint')}</p>
</SettingsForm>

<style>
	.picture { display: grid; justify-items: center; gap: 6px; }
	.actions, .flowers { display: flex; justify-content: center; flex-wrap: wrap; gap: 10px; }
	.actions { column-gap: 20px; row-gap: 0; }
	.clear { justify-self: start; }
	.remove { color: var(--muted); }
	.flowers button {
		display: grid; place-items: center; width: 50px; height: 50px;
		border: 2px solid transparent; border-radius: 50%;
	}
	.flowers button[aria-pressed=true] { border-color: var(--accent); }
	.flowers button:active { transform: scale(.96); }
	.muted { font-size: .93rem; }
</style>
