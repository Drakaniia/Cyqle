/** Pure ISO-8601 `YYYY-MM-DD` date helpers (local calendar arithmetic, no timezone drift). */

export function parseIso(iso: string): Date {
	const [y, m, d] = iso.split('-').map(Number);
	return new Date(y, m - 1, d);
}

export function formatIso(date: Date): string {
	const y = date.getFullYear();
	const m = String(date.getMonth() + 1).padStart(2, '0');
	const d = String(date.getDate()).padStart(2, '0');
	return `${y}-${m}-${d}`;
}

export function addDays(iso: string, days: number): string {
	const d = parseIso(iso);
	d.setDate(d.getDate() + days);
	return formatIso(d);
}

/** Whole days from `a` to `b` (`b - a`). */
export function diffDays(a: string, b: string): number {
	const da = parseIso(a);
	const db = parseIso(b);
	return Math.round((db.getTime() - da.getTime()) / 86_400_000);
}

export function formatShortDate(iso: string, locale = 'en'): string {
	return new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric' }).format(parseIso(iso));
}

export function formatLongDate(iso: string, locale = 'en'): string {
	return new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(parseIso(iso));
}

export function formatMonthYear(year: number, monthIndex: number, locale = 'en'): string {
	return new Intl.DateTimeFormat(locale, { month: 'long', year: 'numeric' }).format(
		new Date(year, monthIndex, 1)
	);
}

export function weekdayShortLabels(locale = 'en'): string[] {
	const fmt = new Intl.DateTimeFormat(locale, { weekday: 'narrow' });
	// 2024-01-01 is a Monday.
	return Array.from({ length: 7 }, (_, i) => fmt.format(new Date(2024, 0, 1 + i)));
}

export interface CalendarCell {
	iso: string;
	day: number;
	inMonth: boolean;
}

/** 42-cell (6-week) Monday-first grid for `(year, monthIndex)`. */
export function monthGrid(year: number, monthIndex: number): CalendarCell[] {
	const first = new Date(year, monthIndex, 1);
	const mondayOffset = (first.getDay() + 6) % 7;
	const start = new Date(year, monthIndex, 1 - mondayOffset);
	const cells: CalendarCell[] = [];
	for (let i = 0; i < 42; i++) {
		const d = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
		cells.push({
			iso: formatIso(d),
			day: d.getDate(),
			inMonth: d.getMonth() === first.getMonth()
		});
	}
	return cells;
}
