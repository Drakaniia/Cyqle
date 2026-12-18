import { IntlMessageFormat } from 'intl-messageformat';
import en from './en.json';

export type MessageKey = keyof typeof en;

const RTL_LANGS = new Set(['ar', 'fa', 'he', 'ps', 'sd', 'ug', 'ur', 'yi']);
const cache = new Map<string, IntlMessageFormat>();

export function isRtlLocale(locale: string): boolean {
	const primary = locale.trim().toLowerCase().split(/[-_]/)[0];
	return RTL_LANGS.has(primary);
}

/** Syncs `<html lang dir>` with the active user locale for TalkBack and RTL layout mirroring. */
export function applyDocumentLocale(locale: string): void {
	if (typeof document === 'undefined') return;
	const clean = locale.trim() || 'en';
	document.documentElement.lang = clean;
	document.documentElement.dir = isRtlLocale(clean) ? 'rtl' : 'ltr';
}

function formatKey(locale: string, key: string, values?: Record<string, unknown>): string {
	const catalog: Record<string, string> = en;
	const pattern = catalog[key];
	if (!pattern) return key;
	const cacheKey = `${locale}:${key}`;
	let msg = cache.get(cacheKey);
	if (!msg) {
		msg = new IntlMessageFormat(pattern, locale);
		cache.set(cacheKey, msg);
	}
	return String(msg.format(values));
}

export function t(key: MessageKey, values?: Record<string, unknown>, locale = 'en'): string {
	return formatKey(locale, key, values);
}

/** Formats a catalog symptom key (`symptom.<key>`) with a readable fallback if missing. */
export function symptomLabel(key: string, locale = 'en'): string {
	const fullKey = `symptom.${key}`;
	const catalog: Record<string, string> = en;
	if (fullKey in catalog) {
		return formatKey(locale, fullKey);
	}
	return key.replace(/_/g, ' ').replace(/^\w/, (c) => c.toUpperCase());
}
