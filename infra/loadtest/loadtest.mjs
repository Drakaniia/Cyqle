#!/usr/bin/env node
/**
 * API p95 latency load test (roadmap Epic 7.2, spec §11).
 * Targets: read p95 < 300 ms, write p95 < 500 ms.
 *
 * Usage:
 *   API_BASE_URL=https://cyqle-api-staging.<subd>.workers.dev node infra/loadtest/loadtest.mjs
 *   API_BASE_URL=... BEARER_TOKEN=<jwt> READ_REQUESTS=40 WRITE_REQUESTS=10 node infra/loadtest/loadtest.mjs
 *   node infra/loadtest/loadtest.mjs --self-test
 */
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import { performance } from 'node:perf_hooks';

const READ_P95_BUDGET_MS = Number(process.env.READ_P95_BUDGET_MS ?? 300);
const WRITE_P95_BUDGET_MS = Number(process.env.WRITE_P95_BUDGET_MS ?? 500);

export function percentile(samples, p) {
	if (samples.length === 0) return 0;
	const sorted = [...samples].sort((a, b) => a - b);
	const idx = Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1);
	return sorted[idx];
}

async function runPool(total, concurrency, task) {
	const durations = [];
	let failures = 0;
	let next = 0;
	async function worker() {
		while (true) {
			const i = next++;
			if (i >= total) return;
			const start = performance.now();
			try {
				await task(i);
				durations.push(performance.now() - start);
			} catch {
				failures++;
			}
		}
	}
	await Promise.all(Array.from({ length: Math.min(concurrency, total) }, worker));
	return { durations, failures };
}

function summarize(label, { durations, failures }, budgetMs) {
	const p50 = percentile(durations, 50).toFixed(1);
	const p95 = percentile(durations, 95);
	const p99 = percentile(durations, 99).toFixed(1);
	const ok = failures === 0 && durations.length > 0 && p95 < budgetMs;
	console.log(
		`${label}: n=${durations.length} failures=${failures} p50=${p50}ms p95=${p95.toFixed(1)}ms p99=${p99}ms budget=<${budgetMs}ms [${ok ? 'PASS' : 'FAIL'}]`
	);
	return ok;
}

if (process.argv.includes('--self-test')) {
	assert.equal(percentile([10, 20, 30, 40, 50, 60, 70, 80, 90, 100], 95), 100);
	assert.equal(percentile([10, 20, 30, 40, 50, 60, 70, 80, 90, 100], 50), 50);
	assert.equal(percentile([], 95), 0);
	console.log('loadtest self-test OK');
	process.exit(0);
}

const baseUrl = (process.env.API_BASE_URL ?? '').replace(/\/+$/, '');
if (!baseUrl) {
	console.error('Set API_BASE_URL (or pass --self-test).');
	process.exit(2);
}

const token = process.env.BEARER_TOKEN ?? '';
const readCount = Number(process.env.READ_REQUESTS ?? 40);
const writeCount = Number(process.env.WRITE_REQUESTS ?? 10);
const concurrency = Number(process.env.CONCURRENCY ?? 5);

const readPath = token ? '/v1/snapshot?since=0' : '/health';
const readHeaders = token ? { Authorization: `Bearer ${token}` } : {};

// Warm up one request before measuring steady-state p95.
await fetch(`${baseUrl}${readPath}`, { headers: readHeaders });

const readRes = await runPool(readCount, concurrency, async () => {
	const res = await fetch(`${baseUrl}${readPath}`, { headers: readHeaders });
	if (!res.ok) throw new Error(`HTTP ${res.status}`);
	await res.arrayBuffer();
});
let allOk = summarize(`READ ${readPath}`, readRes, READ_P95_BUDGET_MS);

if (token && writeCount > 0) {
	// Idempotent write test against a dedicated synthetic past date (2020-01-01) so real logs stay untouched.
	const writeDate = process.env.LOADTEST_DATE ?? '2020-01-01';
	const writeRes = await runPool(writeCount, 1, async (i) => {
		const res = await fetch(`${baseUrl}/v1/logs/${writeDate}`, {
			method: 'PUT',
			headers: {
				Authorization: `Bearer ${token}`,
				'Content-Type': 'application/json',
				'Idempotency-Key': crypto.randomUUID(),
				'If-Match': String(i)
			},
			body: JSON.stringify({ flow: null, symptoms: [], tags: ['loadtest'], note: null })
		});
		if (!res.ok && res.status !== 409) throw new Error(`HTTP ${res.status}`);
		await res.arrayBuffer();
	});
	allOk = summarize(`WRITE PUT /v1/logs/${writeDate}`, writeRes, WRITE_P95_BUDGET_MS) && allOk;
}

process.exit(allOk ? 0 : 1);
