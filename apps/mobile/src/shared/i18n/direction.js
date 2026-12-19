const RTL_LANGS = new Set(['ar', 'fa', 'he', 'ps', 'sd', 'ug', 'ur', 'yi']);

/** @param {string} locale */
export function isRtlLocale(locale) {
	return RTL_LANGS.has(locale.trim().toLowerCase().split(/[-_]/)[0]);
}
