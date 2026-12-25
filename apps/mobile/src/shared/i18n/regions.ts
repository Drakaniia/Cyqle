export const regionalFormats: { code: string; label: string }[] = [
	{ code: 'en', label: 'Default (English)' },
	{ code: 'en-PH', label: 'Philippines' },
	{ code: 'en-US', label: 'United States' },
	{ code: 'en-GB', label: 'United Kingdom' },
	{ code: 'en-CA', label: 'Canada' },
	{ code: 'en-AU', label: 'Australia' },
	{ code: 'en-IE', label: 'Ireland' },
	{ code: 'en-IN', label: 'India' },
	{ code: 'en-NZ', label: 'New Zealand' },
	{ code: 'en-SG', label: 'Singapore' },
	{ code: 'en-ZA', label: 'South Africa' },
	{ code: 'de-DE', label: 'Germany' },
	{ code: 'fr-FR', label: 'France' },
	{ code: 'es-ES', label: 'Spain' },
	{ code: 'id-ID', label: 'Indonesia' },
	{ code: 'ja-JP', label: 'Japan' }
];

export function regionSummary(locale: string, zone: string): string {
	const region = locale === 'en' ? 'English' : regionalFormats.find(item => item.code === locale)?.label;
	const city = zone.split('/').at(-1)?.replaceAll('_', ' ');
	return [region ?? locale, city].join(' · ');
}
