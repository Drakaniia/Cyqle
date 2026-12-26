export type Flow = 'spotting' | 'light' | 'medium' | 'heavy';

export type Mucus = 'dry' | 'sticky' | 'creamy' | 'watery' | 'egg_white';

export type Sex = 'none' | 'protected' | 'unprotected';

export type ExcludeReason = 'pregnancy' | 'postpartum' | 'illness' | 'stress' | 'medication' | 'other';

export interface Cycle {
	id: string;
	start: string;
	end?: string | null;
	excluded: boolean;
	exclude_reason?: ExcludeReason | null;
	keep_outlier: boolean;
	version: number;
}

export interface DayData {
	symptoms?: string[];
	tags?: string[];
	note?: string | null;
	sex?: Sex | null;
	mucus?: Mucus | null;
}

export interface DayLog extends DayData {
	date: string;
	flow?: Flow | null;
	version: number;
}

export interface DayLogPut extends DayData {
	flow?: Flow | null;
}

export type SymptomCategory =
	| 'pain'
	| 'discharge'
	| 'mood'
	| 'energy'
	| 'sleep'
	| 'digestion'
	| 'skin'
	| 'sex_contraception'
	| 'other';

export interface Symptom {
	key: string;
	category: SymptomCategory;
	sort: number;
	retired: boolean;
}

export interface SymptomCatalog {
	version: number;
	items: Symptom[];
}

export type Confidence = 'Low' | 'Medium' | 'High';

export type OvulationSource = 'Calendar' | 'Mucus' | 'Lh' | 'Bbt';

export type Phase = 'Menstrual' | 'Follicular' | 'Ovulatory' | 'Luteal';

export interface Projection {
	start: string;
	range: [string, string];
	wide: [string, string];
	ovulation: string;
	ovulation_source: OvulationSource;
	fertile: [string, string];
	precise: boolean;
}

export interface Forecast {
	cycle_day: number;
	mean_length: number;
	sigma: number;
	confidence: Confidence;
	irregular: boolean;
	late_by: number | null;
	period_length: number;
	luteal_length: number;
	next: Projection[];
	outliers: string[];
	see_clinician: boolean;
}

export type Prediction =
	| 'Empty'
	| { Pregnant: { due_date: string; gestational_age_days: number } }
	| { Cycle: Forecast };

export type Temperature = 'c' | 'f';

export type TestType = 'lh' | 'pregnancy';

export type TestResult = 'negative' | 'positive' | 'peak' | 'faint' | 'invalid';

export interface BbtLog {
	date: string;
	celsius: number;
	time?: string | null;
	disturbed: boolean;
	version: number;
}

export interface BbtLogPut {
	celsius: number;
	time?: string | null;
	disturbed: boolean;
}

export interface TestLog {
	date: string;
	type: TestType;
	result: TestResult;
	version: number;
}

export interface BbtShift {
	ovulation: string;
	cover_line: number;
}

export interface LengthStats {
	count: number;
	mean: number;
	sd: number;
	min: number;
	max: number;
}

export interface CycleRecord {
	start: string;
	length: number;
	excluded: boolean;
	outlier: boolean;
}

export interface Insights {
	cycle_length: LengthStats | null;
	period_length: LengthStats | null;
	regularity: number | null;
	history: CycleRecord[];
}

export interface SymptomPhaseCount {
	key: string;
	menstrual: number;
	follicular: number;
	ovulatory: number;
	luteal: number;
	total: number;
}

export type Avatar = 'lavender' | 'rose' | 'mint' | 'sky';

export interface Profile {
	display_name: string | null;
	birth_date: string | null;
	avatar: Avatar;
	photo: string | null;
}

export type SettingsPatch = Partial<Omit<Me, 'id'>>;

export interface Me {
	profile?: Profile;
	id: string;
	locale: string;
	timezone: string;
	units: { temperature: Temperature };
	typical_cycle_length?: number | null;
	luteal_length?: number | null;
}

export type LifeStage = 'period' | 'ttc' | 'pregnancy' | 'perimenopause';

export interface LifeStageEntry {
	id: string;
	mode: LifeStage;
	started_on: string;
	ended_on?: string | null;
	version: number;
}

export type PregnancyOutcome = 'ongoing' | 'birth' | 'loss' | 'ended';

export interface Pregnancy {
	id: string;
	life_stage_id?: string | null;
	lmp_date: string;
	due_date: string;
	due_override?: string | null;
	outcome: PregnancyOutcome;
	ended_on?: string | null;
	version: number;
}

export interface PregnancyPatch {
	lmp_date?: string;
	due_override?: string | null;
	outcome?: PregnancyOutcome;
	ended_on?: string;
	next_mode?: LifeStage;
	exclude_affected_cycle?: boolean;
}

export type ReminderType =
	| 'period_approaching'
	| 'fertile_window'
	| 'ovulation'
	| 'log_bbt'
	| 'log_symptoms'
	| 'custom_daily'
	| 'birth_control'
	| 'appointment';

export interface ReminderSchedule {
	time: string;
	days_before?: number | null;
	date?: string | null;
}

export interface Reminder {
	id: string;
	type: ReminderType;
	schedule: ReminderSchedule;
	enabled: boolean;
	discreet_text: boolean;
	label?: string | null;
	version: number;
}

export interface ReminderPutItem {
	id?: string | null;
	type: ReminderType;
	schedule: ReminderSchedule;
	enabled: boolean;
	discreet_text: boolean;
	label?: string | null;
}

export interface ReminderSettings {
	reminders: Reminder[];
	discreetNotifications: boolean;
	permissionGranted: boolean;
}

export interface Tracking {
	today: string;
	cycles: Cycle[];
	logs: DayLog[];
	bbt: BbtLog[];
	tests: TestLog[];
	life_stages: LifeStageEntry[];
	pregnancies: Pregnancy[];
	current_mode: LifeStage;
	active_pregnancy: Pregnancy | null;
	bbt_shift: BbtShift | null;
	prediction: Prediction;
	phase: Phase | null;
	insights: Insights;
	symptom_by_phase: SymptomPhaseCount[];
	catalog: SymptomCatalog | null;
	me: Me | null;
	synced: boolean;
	last_synced_at?: number | null;
}

export type ShareScope =
	| 'period_dates'
	| 'predictions'
	| 'fertile_window'
	| 'edit_periods'
	| 'pregnancy'
	| 'full_control';

export interface CheckIn {
	grant_id: string;
	sent_at: number;
	acknowledged: boolean;
}

export interface PartnerEdit {
	id: string;
	grant_id: string | null;
	previous: PartnerPeriod | null;
	period: PartnerPeriod;
	created_at: number;
	undone: boolean;
	can_undo: boolean;
}

export type ShareAction =
	| { action: 'save_period'; owner_id: string; grant_id: string; target: PartnerPeriod['target']; start: string; end: string | null }
	| { action: 'undo'; edit_id: string }
	| { action: 'check_in' | 'acknowledge'; grant_id: string };

export interface ShareInviteResponse {
	id: string;
	token: string;
	invite_url: string;
	scopes: ShareScope[];
	expires_at: number;
}

export interface PendingInvite {
	id: string;
	scopes: ShareScope[];
	expires_at: number;
	created_at: number;
}

export interface PartnerIdentity {
	display_name?: string | null;
	avatar?: Avatar;
	photo?: string | null;
}

export interface ShareGrant {
	id: string;
	owner_id: string;
	partner_id: string;
	scopes: ShareScope[];
	created_at: number;
	partner?: PartnerIdentity | null;
}

export interface SharesList {
	owned: ShareGrant[];
	received: ShareGrant[];
	pending_invites: PendingInvite[];
	edits: PartnerEdit[];
	check_ins: CheckIn[];
}

export interface PartnerPeriod {
	target?: { id: string; version: number } | null;
	start: string;
	end?: string | null;
}

export interface PartnerNextPeriod {
	start: string;
	range: [string, string];
	confidence: Confidence;
	irregular: boolean;
	late_by?: number | null;
}

export interface PartnerFertileWindow {
	start: string;
	end: string;
	precise: boolean;
	ovulation?: string | null;
}

export interface PartnerPregnancy {
	due_date: string;
	gestational_age_days: number;
}

export interface PartnerSummary {
	owner_id: string;
	owner?: PartnerIdentity | null;
	scopes: ShareScope[];
	as_of: string;
	edits: PartnerEdit[];
	check_in?: CheckIn;
	periods?: PartnerPeriod[];
	cycle_day?: number;
	next_period?: PartnerNextPeriod;
	fertile_window?: PartnerFertileWindow;
	pregnancy?: PartnerPregnancy;
}
