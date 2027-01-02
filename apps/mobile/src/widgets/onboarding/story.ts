import type { LifeStage } from '#shared/api/core.ts';

export const goals = [
	{ value: 'period', title: 'Track my cycle', hint: 'Periods, symptoms and predictions', color: '#ed3e70', spread: 1 },
	{ value: 'ttc', title: 'Try to conceive', hint: 'Fertile days and test results', color: '#bd72cd', spread: .72 },
	{ value: 'pregnancy', title: 'Track a pregnancy', hint: 'Due date and weekly updates', color: '#f47b50', spread: 1.23 },
	{ value: 'perimenopause', title: 'Perimenopause', hint: 'Changes in cycle length and flow', color: '#c1547a', spread: .58 }
] as const;

export type Scene = 'welcome' | 'consent' | 'stage' | 'date' | 'length' | 'privacy';

export function scenes(stage: LifeStage | null): Scene[] {
	return stage === 'pregnancy'
		? ['welcome', 'consent', 'stage', 'privacy']
		: ['welcome', 'consent', 'stage', 'date', 'length', 'privacy'];
}
