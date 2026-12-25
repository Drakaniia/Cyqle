<script lang="ts">
	import { untrack } from 'svelte';
	import Camera from '@lucide/svelte/icons/camera';
	import ProfileAvatar from '#entities/tracking/ProfileAvatar.svelte';
	import type { Avatar, Me } from '#entities/tracking/types.ts';
	import { profilePhoto } from '#features/profile-settings/photo.ts';
	import { core, errorText } from '#shared/api/core.ts';
	import { t } from '#shared/i18n/index.ts';
	import Sheet from '#shared/ui/Sheet.svelte';

	let {
		me,
		locale = 'en',
		offline = false,
		onSaved,
		onClose
	}: {
		me: Me;
		locale?: string;
		offline?: boolean;
		onSaved: (updated: Me) => void;
		onClose: () => void;
	} = $props();

	const initial = untrack(() => me.profile);
	const flowers: Avatar[] = ['lavender', 'rose', 'mint', 'sky'];
	let name = $state(initial?.display_name ?? '');
	let avatar = $state<Avatar>(initial?.avatar ?? 'lavender');
	let photo = $state<string | null>(initial?.photo ?? null);
	let fileInput = $state<HTMLInputElement>();
	let reading = $state(false);
	let saving = $state(false);
	let failed = $state<string | null>(null);
	let googleReady = $state(false);

	$effect(() => {
		void core.googlePhotoAvailable().then(
			(ready) => (googleReady = ready),
			() => {}
		);
	});

	async function selectPhoto() {
		const file = fileInput?.files?.[0];
		if (!file || !fileInput) return;
		fileInput.value = '';
		reading = true;
		failed = null;
		try {
			photo = await profilePhoto(file);
		} catch {
			failed = t('profile.photoError', undefined, locale);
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
			failed = errorText(e) ?? t('profile.googlePhotoError', undefined, locale);
		} finally {
			reading = false;
		}
	}

	function chooseFlower(color: Avatar) {
		avatar = color;
		photo = null;
		failed = null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (saving || reading || offline) return;
		saving = true;
		failed = null;
		const profile = {
			display_name: name.trim() || null,
			birth_date: me.profile?.birth_date ?? null,
			avatar,
			photo
		};
		try {
			await core.saveSettings({ profile }, me);
			const refreshed = await core.getMe();
			onSaved(refreshed);
			onClose();
		} catch (err) {
			failed = errorText(err);
		} finally {
			saving = false;
		}
	}
</script>

<Sheet title={t('partner.identityTitle', undefined, locale)} {onClose}>
	<form onsubmit={save}>
		<div class="picture">
			<ProfileAvatar {avatar} {photo} size={84} />
			<input
				hidden
				type="file"
				accept="image/jpeg,image/png,image/webp"
				bind:this={fileInput}
				onchange={selectPhoto}
			/>
			<div class="actions">
				<button
					type="button"
					class="link"
					disabled={reading || saving}
					onclick={() => fileInput?.click()}
				>
					<Camera size={18} aria-hidden="true" />
					{t(photo ? 'profile.changePhoto' : 'profile.choosePhoto', undefined, locale)}
				</button>
				{#if googleReady}
					<button type="button" class="link" disabled={reading || saving} onclick={useGooglePhoto}>
						{t('profile.useGooglePhoto', undefined, locale)}
					</button>
				{/if}
				{#if photo}
					<button
						type="button"
						class="link remove"
						disabled={reading || saving}
						onclick={() => chooseFlower(avatar)}
					>
						{t('profile.removePhoto', undefined, locale)}
					</button>
				{/if}
			</div>
			{#if reading}
				<p class="muted" role="status">{t('profile.photoLoading', undefined, locale)}</p>
			{/if}
			<div role="group" aria-label={t('profile.avatar', undefined, locale)} class="flowers">
				{#each flowers as color (color)}
					<button
						type="button"
						aria-pressed={!photo && color === avatar}
						aria-label={color + ' flower'}
						disabled={reading || saving}
						onclick={() => chooseFlower(color)}
					>
						<ProfileAvatar avatar={color} size={38} />
					</button>
				{/each}
			</div>
		</div>

		<label class="field">
			{t('profile.name', undefined, locale)}
			<input
				autocomplete="nickname"
				maxlength="60"
				placeholder={t('profile.optional', undefined, locale)}
				disabled={saving}
				bind:value={name}
			/>
		</label>

		<p class="muted hint">{t('partner.identityHint', undefined, locale)}</p>
		{#if offline}
			<p class="muted" role="status">{t('settings.offline', undefined, locale)}</p>
		{:else if failed}
			<p class="error" role="alert">{failed}</p>
		{/if}
		<button type="submit" class="btn primary" disabled={saving || reading || offline}>
			{saving ? t('settings.saving', undefined, locale) : t('partner.identitySave', undefined, locale)}
		</button>
	</form>
</Sheet>

<style>
	form { display: grid; gap: 16px; min-width: 0; }
	.picture { display: grid; justify-items: center; gap: 8px; }
	.actions, .flowers { display: flex; justify-content: center; flex-wrap: wrap; gap: 10px; }
	.actions { column-gap: 18px; row-gap: 0; }
	.remove { color: var(--muted); }
	.flowers button {
		display: grid;
		place-items: center;
		width: 48px;
		height: 48px;
		border: 2px solid transparent;
		border-radius: 50%;
		transition: transform 120ms var(--ease-out), border-color 140ms var(--ease-out);
	}
	.flowers button[aria-pressed='true'] { border-color: var(--accent); }
	.flowers button:active { transform: scale(0.96); }
	.hint { font-size: 0.9rem; }
</style>
