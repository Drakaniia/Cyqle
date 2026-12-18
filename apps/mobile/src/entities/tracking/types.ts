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

export type OvulationSource = 'Calendar' | 'Lh' | 'Bbt';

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

export interface Me {
	id: string;
	locale: string;
	timezone: string;
	units: { temperature: Temperature };
	typical_cycle_length?: number | null;
	luteal_length?: number | null;
}

export interface Tracking {
	today: string;
	cycles: Cycle[];
	logs: DayLog[];
	bbt: BbtLog[];
	tests: TestLog[];
	bbt_shift: BbtShift | null;
	prediction: Prediction;
	phase: Phase | null;
	insights: Insights;
	symptom_by_phase: SymptomPhaseCount[];
	catalog: SymptomCatalog | null;
	me: Me | null;
	synced: boolean;
}
