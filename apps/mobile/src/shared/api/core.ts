// Typed wrappers over the Rust core's IPC commands. The webview has no network access of its
// own; everything goes through these.
import { invoke } from '@tauri-apps/api/core';
import type {
	BbtLogPut,
	DayLog,
	DayLogPut,
	ExcludeReason,
	Me,
	Temperature,
	TestResult,
	TestType,
	Tracking
} from '#entities/tracking/types.ts';

export type { Me };

export type LifeStage = 'period' | 'ttc' | 'pregnancy' | 'perimenopause';

export interface Launch {
	signedIn: boolean;
	lifeStage: LifeStage | null;
}

export type AppIcon = 'default' | 'discreet';

/** Mirrors `error::Error` in the core. */
export type CoreError =
	| { kind: 'offline' }
	| { kind: 'signed_out' }
	| { kind: 'cancelled' }
	| { kind: 'conflict'; message: DayLog | null }
	| { kind: 'api'; message: string }
	| { kind: 'internal'; message: string };

export const core = {
	launchState: () => invoke<Launch>('launch_state'),
	requestCode: (email: string) => invoke<void>('request_code', { email }),
	verifyCode: (email: string, code: string) => invoke<void>('verify_code', { email, code }),
	signInWithGoogle: () => invoke<void>('sign_in_with_google'),
	getMe: () => invoke<Me>('get_me'),
	setLifeStage: (stage: LifeStage) => invoke<void>('set_life_stage', { stage }),
	signOut: () => invoke<void>('sign_out'),
	setSecureScreen: (enabled: boolean) => invoke<void>('set_secure_screen', { enabled }),
	setAppIcon: (icon: AppIcon) => invoke<void>('set_app_icon', { icon }),

	sync: () => invoke<void>('sync'),
	getTracking: () => invoke<Tracking>('get_tracking'),
	saveCycleBasics: (lastStart: string | null, typicalLength: number | null) =>
		invoke<void>('save_cycle_basics', { lastStart, typicalLength }),
	startPeriod: (start: string) => invoke<void>('start_period', { start }),
	endPeriod: (id: string, version: number, end: string | null) =>
		invoke<void>('end_period', { id, version, end }),
	deletePeriod: (id: string, version: number) => invoke<void>('delete_period', { id, version }),
	saveDayLog: (date: string, version: number, log: DayLogPut) =>
		invoke<void>('save_day_log', { date, version, log }),
	saveBbt: (date: string, version: number, bbt: BbtLogPut | null) =>
		invoke<void>('save_bbt', { date, version, bbt }),
	saveTest: (date: string, kind: TestType, version: number, result: TestResult | null) =>
		invoke<void>('save_test', { date, kind, version, result }),
	updateCycleExclusion: (
		id: string,
		version: number,
		excluded: boolean,
		excludeReason: ExcludeReason | null,
		keepOutlier: boolean
	) =>
		invoke<void>('update_cycle_exclusion', {
			id,
			version,
			excluded,
			excludeReason,
			keepOutlier
		}),
	saveFertilitySettings: (temperature: Temperature | null, lutealLength?: number | null) =>
		invoke<void>('save_fertility_settings', {
			temperature,
			...(lutealLength !== undefined ? { lutealLength } : {})
		})
};

export function isCoreError(e: unknown): e is CoreError {
	return typeof e === 'object' && e !== null && 'kind' in e;
}

/** Text for the user. Internal errors are logged, never shown verbatim. */
export function errorText(e: unknown): string | null {
	if (!isCoreError(e)) {
		console.error(e);
		return 'Something went wrong. Please try again.';
	}
	switch (e.kind) {
		case 'cancelled':
			return null;
		case 'offline':
			return 'You’re offline. Connect to save changes.';
		case 'signed_out':
			return 'Your session ended. Please sign in again.';
		case 'conflict':
			return 'This day changed on another device.';
		case 'api':
			return apiText[e.message] ?? 'Something went wrong. Please try again.';
		case 'internal':
			console.error(e.message);
			return 'Something went wrong. Please try again.';
	}
}

// RFC 7807 titles from the API, mapped to plain language.
const apiText: Record<string, string> = {
	'Invalid Email': 'That email address doesn’t look right.',
	'Invalid Or Expired Code': 'That code is wrong or has expired.',
	'Too Many Codes Requested': 'A code was sent recently. Wait a minute, or try again tomorrow.',
	'Google Email Not Verified': 'Verify your Google account’s email, then try again.',
	'Database Unavailable': 'The service is busy. Please try again in a moment.',
	'Too Many Requests': 'Too many attempts. Wait a minute and try again.',
	'Invalid Google Token': 'Google sign-in failed. Please try again.',
	'Account Linked To Another Google Account':
		'This email is already linked to a different Google account.',
	'Email Delivery Not Configured': 'Email sign-in isn’t available yet. Use Google instead.',
	'Overlapping Period': 'That overlaps an existing period.',
	'Future Period Start': 'A period can’t start in the future.',
	'Invalid Period Dates': 'The end date must be on or after the start date.',
	'Version Conflict': 'This changed on another device. Refreshing…',
	'Invalid Temperature': 'Enter a temperature between 34.0 °C and 42.0 °C (93.2 °F to 107.6 °F).',
	'Invalid Time': 'Use 24-hour HH:MM format for the reading time.',
	'Invalid Test Result': 'That test result isn’t valid for the selected test type.',
	'Invalid Luteal Length': 'Luteal phase length must be between 10 and 16 days.'
};
