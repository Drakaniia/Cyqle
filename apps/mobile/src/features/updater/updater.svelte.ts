import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import {
	core,
	errorText,
	type UpdateInfo,
	type UpdateProgress
} from '#shared/api/core.ts';

export type UpdaterStatus =
	| 'idle'
	| 'checking'
	| 'up-to-date'
	| 'available'
	| 'downloading'
	| 'needs-permission'
	| 'installing'
	| 'error';

const LAST_CHECK_KEY = 'cyqle.updater.lastCheckAt';
const SKIPPED_VERSION_KEY = 'cyqle.updater.skippedVersion';
const CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

function readStorage(key: string): string | null {
	try {
		return typeof localStorage === 'undefined' ? null : localStorage.getItem(key);
	} catch {
		return null;
	}
}

function writeStorage(key: string, value: string | null) {
	try {
		if (typeof localStorage === 'undefined') return;
		if (value === null) localStorage.removeItem(key);
		else localStorage.setItem(key, value);
	} catch {
		// Ignore storage quota or private-mode errors.
	}
}

class UpdaterStore {
	status = $state<UpdaterStatus>('idle');
	info = $state<UpdateInfo | null>(null);
	progress = $state<UpdateProgress>({ downloaded: 0, total: null, percent: null });
	error = $state<string | null>(null);
	open = $state(false);

	#checking = false;
	#unlisten: UnlistenFn | null = null;

	get busy() {
		return this.status === 'checking' || this.status === 'downloading';
	}

	async check({ manual = false }: { manual?: boolean } = {}) {
		if (this.#checking || this.status === 'downloading') return;
		if (!manual) {
			const last = Number(readStorage(LAST_CHECK_KEY) ?? '0');
			if (Number.isFinite(last) && last > 0 && Date.now() - last < CHECK_INTERVAL_MS) {
				return;
			}
		}

		this.#checking = true;
		this.error = null;
		if (manual) {
			this.status = 'checking';
			this.open = true;
		}

		try {
			const next = await core.checkForUpdate();
			writeStorage(LAST_CHECK_KEY, String(Date.now()));
			this.info = next;

			if (!next.available) {
				if (manual) this.status = 'up-to-date';
				else this.status = 'idle';
				return;
			}

			const skipped = readStorage(SKIPPED_VERSION_KEY);
			if (!manual && skipped === next.latestVersion) {
				this.status = 'available';
				return;
			}

			this.status = 'available';
			this.open = true;
		} catch (e) {
			if (manual) {
				this.status = 'error';
				this.error = errorText(e) ?? 'Could not check for updates right now.';
			}
		} finally {
			this.#checking = false;
		}
	}

	async install() {
		const info = this.info;
		if (!info?.downloadUrl || !info.checksumUrl || !info.assetName) return;
		if (this.status === 'downloading') return;

		this.error = null;
		this.status = 'downloading';
		this.progress = { downloaded: 0, total: info.sizeBytes ?? null, percent: 0 };

		this.#cleanupListener();
		try {
			this.#unlisten = await listen<UpdateProgress>('update-progress', (event) => {
				this.progress = event.payload;
			});
			const result = await core.downloadAndInstallUpdate(
				info.downloadUrl,
				info.checksumUrl,
				info.assetName
			);
			if (result.needsPermission) {
				this.status = 'needs-permission';
			} else if (result.started) {
				this.status = 'installing';
			} else {
				this.status = 'up-to-date';
			}
		} catch (e) {
			this.status = 'error';
			this.error = errorText(e) ?? 'The update download failed. Please try again.';
		} finally {
			this.#cleanupListener();
		}
	}

	later() {
		if (this.status === 'downloading') return;
		this.open = false;
	}

	skip() {
		if (this.status === 'downloading') return;
		if (this.info?.latestVersion) {
			writeStorage(SKIPPED_VERSION_KEY, this.info.latestVersion);
		}
		this.open = false;
	}

	#cleanupListener() {
		if (this.#unlisten) {
			this.#unlisten();
			this.#unlisten = null;
		}
	}
}

export const updater = new UpdaterStore();
