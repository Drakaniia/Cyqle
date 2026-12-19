import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { IntlMessageFormat } from 'intl-messageformat';
import { isRtlLocale } from '../src/shared/i18n/direction.js';

const src = fileURLToPath(new URL('../src/', import.meta.url));
const messages = JSON.parse(readFileSync(join(src, 'shared/i18n/en.json'), 'utf8'));

for (const [key, value] of Object.entries(messages)) {
	assert.ok(typeof value === 'string' && value.trim(), `Empty message: ${key}`);
	assert.doesNotThrow(() => new IntlMessageFormat(value, 'en'), `Invalid ICU message: ${key}`);
}

const used = new Set();
for (const file of readdirSync(src, { recursive: true })) {
	if (!/\.(ts|svelte)$/.test(file)) continue;
	const source = readFileSync(join(src, file), 'utf8');
	for (const match of source.matchAll(/\bt\(\s*['"]([^'"]+)['"]/g)) used.add(match[1]);
}

for (const tab of ['home', 'calendar', 'log', 'insights', 'profile']) used.add(`nav.${tab}`);
for (const flow of ['none', 'spotting', 'light', 'medium', 'heavy']) used.add(`log.flow.${flow}`);
for (const key of used) assert.ok(Object.hasOwn(messages, key), `Missing message: ${key}`);

for (const locale of ['ar', 'fa-IR', 'he_IL', 'UR']) assert.ok(isRtlLocale(locale));
for (const locale of ['en', 'fr-FR', 'fil-PH']) assert.ok(!isRtlLocale(locale));
console.log(`Checked ${Object.keys(messages).length} ICU messages, ${used.size} UI keys and locale direction.`);
