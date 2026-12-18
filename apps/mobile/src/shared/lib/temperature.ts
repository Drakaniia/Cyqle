import type { Temperature } from '#entities/tracking/types.ts';

export function cToF(celsius: number): number {
	return (celsius * 9) / 5 + 32;
}

export function fToC(fahrenheit: number): number {
	return ((fahrenheit - 32) * 5) / 9;
}

export function displayTemp(celsius: number, unit: Temperature): number {
	return unit === 'f' ? cToF(celsius) : celsius;
}

export function toCelsius(value: number, unit: Temperature): number {
	return unit === 'f' ? fToC(value) : value;
}

export function formatTemp(celsius: number, unit: Temperature): string {
	const v = displayTemp(celsius, unit);
	return `${v.toFixed(2)} °${unit.toUpperCase()}`;
}

export function tempBounds(unit: Temperature): { min: number; max: number; step: number; placeholder: string } {
	return unit === 'f'
		? { min: 93.2, max: 107.6, step: 0.05, placeholder: '97.70' }
		: { min: 34.0, max: 42.0, step: 0.05, placeholder: '36.50' };
}
