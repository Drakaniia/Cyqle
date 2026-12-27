// Typed wrappers over the Rust core's IPC commands. The webview has no network access of its
// own; everything goes through these.
import { invoke } from '@tauri-apps/api/core';
import type {
	BbtLogPut,
	DayLog,
	DayLogPut,
	ExcludeReason,
	LifeStage,
	Me,
	PartnerSummary,
	PregnancyPatch,
	ReminderPutItem,
	ReminderSettings,
	ShareAction,
	ShareGrant,
	ShareInviteResponse,
	ShareScope,
	SharesList,
	SettingsPatch,
	TestResult,
	TestType,
	Tracking
} from '#entities/tracking/types.ts';

export type { LifeStage, Me };

export interface Launch {
	signedIn: boolean;
	guest: boolean;
	lifeStage: LifeStage | null;
	hasData: boolean;
	locked: boolean;
}

export interface LockStatus {
	enabled: boolean;
	locked: boolean;
	biometricEnabled: boolean;
	biometricAvailable: boolean;
	timeoutSecs: number;
}

export interface DiscreetStatus {
	secureScreen: boolean;
	icon: AppIcon;
}

export interface SessionInfo {
	id: string;
	platform: 'android' | 'ios';
	created_at: number;
	last_seen: number;
	current: boolean;
}

export interface AccountDeleteResponse {
	deleted_at: number;
	purge_after: number;
}

export interface UpdateInfo {
	currentVersion: string;
	latestVersion: string;
	available: boolean;
	releaseNotes: string;
	publishedAt: string | null;
	downloadUrl: string | null;
	checksumUrl: string | null;
	assetName: string | null;
	sizeBytes: number | null;
}

export interface UpdateProgress {
	downloaded: number;
	total: number | null;
	percent: number | null;
}

export interface InstallResult {
	started: boolean;
	needsPermission: boolean;
	path: string;
}

export type AppIcon = 'default' | 'discreet';

export interface GooglePhoto {
	mime: string;
	data: string;
}

/** Mirrors `error::Error` in the core. */
export type CoreError =
	| { kind: 'offline' }
	| { kind: 'signed_out' }
	| { kind: 'cancelled' }
	| { kind: 'conflict'; message: DayLog | null }
	| { kind: 'api'; message: string }
	| { kind: 'unsupported'; message: string }
	| { kind: 'internal'; message: string };

export interface BackupPreview {
	owner: string;
	created_at: string;
	periods: number;
	daily_logs: number;
	temperatures: number;
	tests: number;
	stages: number;
	pregnancies: number;
	typical_length: number | null;
	sync_pending: boolean;
}

export const core = {
	exportBackup: (password: string | null) => invoke<boolean>('export_backup', { password }),
	pickBackup: () => invoke<string | null>('pick_backup'),
	importBackup: (file: string, password: string | null, confirmOwner: string | null) =>
		invoke<BackupPreview>('import_backup', { file, password, confirmOwner }),
	launchState: () => invoke<Launch>('launch_state'),
	enterGuestMode: () => invoke<void>('enter_guest_mode'),
	requestCode: (email: string) => invoke<void>('request_code', { email }),
	verifyCode: (email: string, code: string) => invoke<void>('verify_code', { email, code }),
	signInWithPassword: (email: string, password: string) =>
		invoke<void>('sign_in_with_password', { email, password }),
	signUpWithPassword: (email: string, password: string, name: string) =>
		invoke<void>('sign_up_with_password', { email, password, name }),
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
	endPeriod: (id: string, version: number, end: string | null, start?: string) =>
		invoke<void>('end_period', { id, version, start, end }),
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
	saveSettings: (patch: SettingsPatch, original: Me | null) =>
		invoke<void>('save_settings', { patch, original }),
	googlePhotoAvailable: () => invoke<boolean>('google_photo_available'),
	googlePhoto: () => invoke<GooglePhoto | null>('google_photo'),
	switchLifeStage: (mode: LifeStage, startedOn?: string | null) =>
		invoke<void>('switch_life_stage', { mode, startedOn: startedOn ?? null }),
	startPregnancy: (lmpDate: string, dueOverride?: string | null, startedOn?: string | null) =>
		invoke<void>('start_pregnancy', {
			lmpDate,
			dueOverride: dueOverride ?? null,
			startedOn: startedOn ?? null
		}),
	updatePregnancy: (id: string, version: number, patch: PregnancyPatch) =>
		invoke<void>('update_pregnancy', { id, version, patch }),
	getReminders: () => invoke<ReminderSettings>('get_reminders'),
	saveReminders: (items: ReminderPutItem[], discreetNotifications: boolean) =>
		invoke<void>('save_reminders', { items, discreetNotifications }),
	requestNotificationPermission: () => invoke<boolean>('request_notification_permission'),
	rescheduleLocalNotifications: () => invoke<void>('reschedule_local_notifications'),
	listShares: () => invoke<SharesList>('list_shares'),
	takePartnerInvite: () => invoke<string | null>('take_partner_invite'),
	partnerReminder: (enabled: boolean | null = null) => invoke<number>('partner_reminder', { enabled }),
	shareAction: (body: ShareAction) => invoke<void>('share_action', { body }),
	createShareInvite: (scopes: ShareScope[]) =>
		invoke<ShareInviteResponse>('create_share_invite', { scopes }),
	redeemShareInvite: (token: string) => invoke<ShareGrant>('redeem_share_invite', { token }),
	updateShareScopes: (id: string, scopes: ShareScope[]) =>
		invoke<ShareGrant>('update_share_scopes', { id, scopes }),
	revokeShare: (id: string) => invoke<void>('revoke_share', { id }),
	getPartnerSummary: (ownerId: string) =>
		invoke<PartnerSummary>('get_partner_summary', { ownerId }),
	setPartnerControl: (ownerId: string | null) =>
		invoke<void>('set_partner_control', { ownerId }),
	exportDoctorPdf: () => invoke<string>('export_doctor_pdf'),
	getLockStatus: () => invoke<LockStatus>('get_lock_status'),
	configureAppLock: (
		enabled: boolean,
		pin: string | null,
		biometricEnabled: boolean,
		timeoutSecs: number
	) =>
		invoke<void>('configure_app_lock', {
			enabled,
			pin,
			biometricEnabled,
			timeoutSecs
		}),
	unlockWithPin: (pin: string) => invoke<void>('unlock_with_pin', { pin }),
	unlockWithBiometric: () => invoke<void>('unlock_with_biometric'),
	lockApp: () => invoke<void>('lock_app'),
	getDiscreetStatus: () => invoke<DiscreetStatus>('get_discreet_status'),
	exportCrashLog: () => invoke<boolean>('export_crash_log'),
	clearCrashLog: () => invoke<void>('clear_crash_log'),
	listSessions: () => invoke<SessionInfo[]>('list_sessions'),
	revokeSession: (id: string) => invoke<void>('revoke_session', { id }),
	exportAccountJson: () => invoke<string>('export_account_json'),
	deleteAccount: () => invoke<AccountDeleteResponse>('delete_account'),
	checkForUpdate: () => invoke<UpdateInfo>('check_for_update'),
	downloadAndInstallUpdate: (downloadUrl: string, checksumUrl: string, assetName: string) =>
		invoke<InstallResult>('download_and_install_update', {
			downloadUrl,
			checksumUrl,
			assetName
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
			return apiText[e.message] ?? (e.message.trim() || 'Something went wrong. Please try again.');
		case 'unsupported':
			return e.message;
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
	'Google Sign-In Redirect Unsupported':
		'Google sign-in isn’t configured for native sign-in on this server yet. Please use email instead.',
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
	'Profile Not Saved': 'The server could not save your profile. Try again later.',
	'Google Photo Unavailable': 'Couldn’t load your Google photo. Try again or choose one from your device.',
	'Precondition Failed': 'Settings changed on another device. Close and reopen settings to try again.',
	'Invalid Timezone': 'Choose a valid time zone.',
	'Invalid Birth Date': 'Choose a birth date between 1900 and today.',
	'Invalid Display Name': 'Use up to 60 characters for your name.',
	'Invalid Profile Photo': 'Choose a different photo.',
	'Invalid Cycle Length': 'Cycle length must be between 18 and 60 days.',
	'Invalid Luteal Length': 'Luteal phase length must be between 10 and 16 days.',
	'Active Pregnancy Must Be Ended First': 'End your current pregnancy before switching to another mode.',
	'Pregnancy Already Active': 'Pregnancy mode is already active.',
	'LMP After Start Date': 'Last menstrual period date must be on or before the start date.',
	'Due Date Must Follow LMP': 'Due date must be after the last menstrual period date.',
	'Invalid End Date': 'End date must be between the LMP date and today.',
	'Start Before Current Stage': 'A new stage cannot start before the current stage started.',
	'Invalid Reminder Time': 'Use 24-hour HH:MM format for reminder times.',
	'Invalid Lead Days': 'Lead time must be between 0 and 7 days.',
	'Appointment Requires Date': 'Choose a date for your appointment reminder.',
	'Too Many Reminders': 'You can save up to 32 reminders.',
	'At Least One Scope Required': 'Choose at least one item to share.',
	'Notifications Disabled': 'Allow notifications in Android settings to receive a reminder.',
	'End Before Start': 'The end date must be on or after the start date.',
	'Date In Future': 'Choose today or an earlier date.',
	'Period Changed': 'This period changed. Refresh before editing again.',
	'Check In Unavailable': 'Check-ins are available once a day after the last one is acknowledged.',
	'Invalid Invite Token': 'Enter a valid invite link or code.',
	'Invite Invalid Or Expired': 'That invite link is invalid, expired, or already used.',
	'Cannot Redeem Own Invite': 'You cannot redeem your own invite link.',
	'Share Not Found': 'That shared view is no longer active.',
	'Wrong PIN': 'That PIN is incorrect. Try again.',
	'Export Not Found Or Expired': 'That export link expired. Request a new export.',
	'Invalid Update Asset': 'The update package name is invalid.',
	'Untrusted Update Source': 'The update URL is not from the official Cyqle release repository.',
	'Update Check Failed': 'Could not check for updates right now.',
	'Update Rate Limited': 'GitHub is rate-limiting update checks on this network. Try again in a bit.',
	'Update Checksum Failed': 'Could not download the verification checksum.',
	'Update Checksum Missing': 'The release is missing a checksum for this APK.',
	'Update Download Failed': 'The update download failed. Please try again.',
	'Update Checksum Mismatch': 'The downloaded file failed verification and was discarded.'
};
