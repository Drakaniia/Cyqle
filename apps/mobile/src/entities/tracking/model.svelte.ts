import { core, errorText, isCoreError } from '#shared/api/core.ts';
import type {
	BbtLogPut,
	DayLogPut,
	ExcludeReason,
	LifeStage,
	Me,
	PregnancyPatch,
	SettingsPatch,
	TestResult,
	TestType,
	Tracking
} from './types.ts';

class TrackingStore {
	data = $state<Tracking | null>(null);
	offline = $state(false);
	syncing = $state(false);
	error = $state<string | null>(null);
	partnerMode = $state(false);
	private onSignedOut: (() => void) | null = null;

	setSignedOutHandler(fn: () => void) {
		this.onSignedOut = fn;
	}

	async loadCache(): Promise<void> {
		try {
			this.data = await core.getTracking();
		} catch (e) {
			this.handleError(e);
		}
	}

	async syncNow(): Promise<void> {
		if (this.syncing) return;
		this.syncing = true;
		this.error = null;
		try {
			await core.sync();
			this.offline = false;
			this.data = await core.getTracking();
			if (!this.partnerMode) void core.rescheduleLocalNotifications().catch(() => {});
		} catch (e) {
			if (isCoreError(e) && e.kind === 'offline') {
				this.offline = true;
				if (!this.data) await this.loadCache();
			} else {
				this.handleError(e);
			}
		} finally {
			this.syncing = false;
		}
	}

	async startPeriod(start: string): Promise<boolean> {
		return this.runWrite(() => core.startPeriod(start));
	}

	async endPeriod(id: string, version: number, end: string | null, start?: string): Promise<boolean> {
		return this.runWrite(() => core.endPeriod(id, version, end, start));
	}

	async deletePeriod(id: string, version: number): Promise<boolean> {
		return this.runWrite(() => core.deletePeriod(id, version));
	}

	async saveCycleBasics(lastStart: string | null, typicalLength: number | null): Promise<boolean> {
		return this.runWrite(() => core.saveCycleBasics(lastStart, typicalLength));
	}

	async saveBbt(date: string, version: number, bbt: BbtLogPut | null): Promise<boolean> {
		return this.runWrite(() => core.saveBbt(date, version, bbt));
	}

	async saveTest(
		date: string,
		kind: TestType,
		version: number,
		result: TestResult | null
	): Promise<boolean> {
		return this.runWrite(() => core.saveTest(date, kind, version, result));
	}

	async updateCycleExclusion(
		id: string,
		version: number,
		excluded: boolean,
		excludeReason: ExcludeReason | null,
		keepOutlier: boolean
	): Promise<boolean> {
		return this.runWrite(() =>
			core.updateCycleExclusion(id, version, excluded, excludeReason, keepOutlier)
		);
	}

	async saveSettings(patch: SettingsPatch, original: Me | null): Promise<boolean> {
		const saved = await this.runWrite(async () => {
			try {
				await core.saveSettings(patch, original);
			} catch (e) {
				if (isCoreError(e) && e.kind === 'api' && e.message === 'Precondition Failed') {
					await this.syncNow();
				}
				throw e;
			}
		});
		if (
			saved &&
			!this.partnerMode &&
			('timezone' in patch || 'typical_cycle_length' in patch || 'luteal_length' in patch)
		) {
			void core.rescheduleLocalNotifications().catch(() => {});
		}
		return saved;
	}

	async switchLifeStage(mode: LifeStage, startedOn?: string | null): Promise<boolean> {
		return this.runWrite(() => core.switchLifeStage(mode, startedOn));
	}

	async startPregnancy(
		lmpDate: string,
		dueOverride?: string | null,
		startedOn?: string | null
	): Promise<boolean> {
		return this.runWrite(() => core.startPregnancy(lmpDate, dueOverride, startedOn));
	}

	async updatePregnancy(id: string, version: number, patch: PregnancyPatch): Promise<boolean> {
		return this.runWrite(() => core.updatePregnancy(id, version, patch));
	}

	/** Throws `CoreError` on `conflict` so the caller can show the keep-mine-or-theirs prompt. */
	async saveDayLog(date: string, version: number, log: DayLogPut): Promise<boolean> {
		this.error = null;
		try {
			await core.saveDayLog(date, version, log);
			this.offline = false;
			this.data = await core.getTracking();
			return true;
		} catch (e) {
			if (isCoreError(e) && e.kind === 'conflict') {
				this.offline = false;
				this.data = await core.getTracking();
				throw e;
			}
			this.handleError(e);
			return false;
		}
	}

	reset() {
		this.data = null;
		this.offline = false;
		this.syncing = false;
		this.error = null;
		this.partnerMode = false;
	}

	private async runWrite(fn: () => Promise<void>): Promise<boolean> {
		this.error = null;
		try {
			await fn();
			this.offline = false;
			this.data = await core.getTracking();
			return true;
		} catch (e) {
			this.handleError(e);
			return false;
		}
	}

	private handleError(e: unknown) {
		if (isCoreError(e)) {
			if (e.kind === 'offline') {
				this.offline = true;
				return;
			}
			if (e.kind === 'signed_out') {
				this.onSignedOut?.();
				return;
			}
		}
		this.error = errorText(e);
	}
}

export const trackingStore = new TrackingStore();
