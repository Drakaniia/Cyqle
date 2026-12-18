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

export interface Tracking {
	today: string;
	cycles: Cycle[];
	logs: DayLog[];
	prediction: Prediction;
	phase: Phase | null;
	catalog: SymptomCatalog | null;
	synced: boolean;
}
