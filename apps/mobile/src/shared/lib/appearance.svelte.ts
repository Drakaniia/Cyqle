export type Appearance = 'light' | 'dark' | 'system';
export type ResolvedTheme = 'light' | 'dark';

const STORAGE_KEY = 'cyqle.appearance';
const DARK_BG = '#21161d';
const LIGHT_BG = '#fff9f7';

declare global {
	interface Window {
		CyqleAppearance?: {
			setTheme: (resolved: ResolvedTheme, mode: Appearance) => void;
		};
	}
}

function isAppearance(value: unknown): value is Appearance {
	return value === 'light' || value === 'dark' || value === 'system';
}

function readStoredMode(): Appearance {
	if (typeof localStorage === 'undefined') return 'light';
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		return isAppearance(raw) ? raw : 'light';
	} catch {
		return 'light';
	}
}

function resolveTheme(mode: Appearance): ResolvedTheme {
	if (mode === 'system') {
		if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
			return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
		}
		return 'light';
	}
	return mode;
}

function syncDocument(mode: Appearance, resolved: ResolvedTheme): void {
	if (typeof document === 'undefined') return;
	const root = document.documentElement;
	root.dataset.theme = resolved;
	root.style.colorScheme = resolved;

	const schemeMeta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
	if (schemeMeta) schemeMeta.content = mode === 'system' ? 'light dark' : resolved;

	const themeMeta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
	if (themeMeta) themeMeta.content = resolved === 'dark' ? DARK_BG : LIGHT_BG;

	if (typeof window !== 'undefined') {
		window.CyqleAppearance?.setTheme(resolved, mode);
	}
}

const initialMode = readStoredMode();
let mode = $state<Appearance>(initialMode);
let resolved = $state<ResolvedTheme>(resolveTheme(initialMode));
let initialized = false;

export const appearance = {
	get mode(): Appearance {
		return mode;
	},
	get resolved(): ResolvedTheme {
		return resolved;
	},
	set(next: Appearance): void {
		mode = next;
		resolved = resolveTheme(next);
		if (typeof localStorage !== 'undefined') {
			try {
				localStorage.setItem(STORAGE_KEY, next);
			} catch {
				// Ignore storage failures in restricted webviews.
			}
		}
		syncDocument(mode, resolved);
	}
};

export function initAppearance(): void {
	if (initialized || typeof window === 'undefined') return;
	initialized = true;

	mode = readStoredMode();
	resolved = resolveTheme(mode);
	syncDocument(mode, resolved);

	if (typeof window.matchMedia === 'function') {
		const media = window.matchMedia('(prefers-color-scheme: dark)');
		const handleChange = () => {
			if (mode !== 'system') return;
			resolved = media.matches ? 'dark' : 'light';
			syncDocument(mode, resolved);
		};
		media.addEventListener('change', handleChange);
	}
}
