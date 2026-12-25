import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { preview } from 'vite';

// Test the production UI without a real account, device, or health records.
function mockCore({ android, setup, locale }) {
	const me = { locale, units: { temperature: 'c' } };
	const replies = {
		get_lock_status: { enabled: false },
		launch_state: { signedIn: false, guest: !setup, lifeStage: setup ? null : 'period' },
		get_me: me,
		get_tracking: {
			me, today: '2026-12-25', current_mode: 'period', prediction: 'Empty',
			cycles: [], logs: [], bbt: [], tests: [], life_stages: [], symptom_by_phase: [],
			insights: { history: [], regularity: null }, catalog: null
		}
	};

	window.isTauri = android;
	window.__TAURI_INTERNALS__ = {
		invoke: async (command) => replies[command]
	};
	window.androidBack = () => !window.dispatchEvent(new Event('cyqle-back', { cancelable: true }));
}

async function openApp(browser, url, { width = 390, android = true, setup = false, rtl = false } = {}) {
	const page = await browser.newPage({
		viewport: { width, height: 720 }, hasTouch: true, isMobile: true,
		userAgent: 'Mozilla/5.0 (Linux; Android 14) Mobile',
		colorScheme: rtl ? 'dark' : 'light', reducedMotion: rtl ? 'reduce' : 'no-preference'
	});
	page.setDefaultTimeout(6000);
	const errors = [];
	page.on('pageerror', (error) => errors.push(error.message));
	await page.addInitScript(mockCore, { android, setup, locale: rtl ? 'ar' : 'en' });
	await page.goto(url);
	await page.locator(setup ? 'footer' : 'nav').waitFor();

	const tab = (name) => page.locator('nav').getByRole('button', { name, exact: true });
	const current = (name) => page.locator(`nav button[aria-current="page"][aria-label="${name}"]`).waitFor();
	async function back() {
		if (android) assert.equal(await page.evaluate(() => window.androidBack()), true);
		else await page.evaluate(() => history.back());
	}
	async function close() {
		if (android) assert.equal(await page.evaluate(() => window.androidBack()), false);
		assert.deepEqual(errors, []);
		await page.close();
	}
	return { page, tab, current, back, close };
}

async function swipe(page, x, dx, dy = 0) {
	const client = await page.context().newCDPSession(page);
	for (let i = 0; i <= 10; i++) {
		await client.send('Input.dispatchTouchEvent', {
			type: i ? 'touchMove' : 'touchStart',
			touchPoints: [{ x: x + dx * i / 10, y: 340 + dy * i / 10 }]
		});
	}
	await client.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
	await client.detach();
}

async function tracking(browser, url, options) {
	const { page, tab, current, back, close } = await openApp(browser, url, options);
	const settle = () => page.evaluate(async () => {
		await new Promise(requestAnimationFrame);
		await Promise.allSettled(document.getAnimations().map((animation) => animation.finished));
	});

	await tab('Calendar').tap();
	await current('Calendar');
	await settle();
	assert.ok((await page.locator('.months button').count()) >= 365, 'continuous scroll calendar loads at least 13 months initially');
	const buttons = await page.locator('nav button').evaluateAll((items) =>
		items.map((item) => [item.offsetWidth, item.offsetHeight]));
	assert.equal(buttons.length, 5);
	assert.ok(buttons.every(([w, h]) => w >= 48 && h >= 48));
	assert.ok(await tab('Calendar').locator('span').evaluate((label) =>
		label.offsetWidth > 0 && label.scrollWidth <= label.clientWidth));
	await swipe(page, 160, 0, -160);
	await current('Calendar');
	await swipe(page, 160, 24);
	await settle();
	await current('Calendar');
	await swipe(page, options.rtl ? 48 : 270, options.rtl ? 180 : -180);
	await current('Log');
	await settle();
	// A horizontal fling must not swallow the first tap on a different tab.
	await tab('Profile').tap();
	await current('Profile');
	await back();
	await current('Log');
	await settle();
	await page.locator('textarea').fill('Unsaved draft');
	await tab('Insights').tap();
	await current('Insights');
	await settle();
	await tab('Profile').tap();
	await current('Profile');
	await settle();
	await tab('Profile').tap();
	await page.locator('.profile .row').first().tap();
	await page.locator('dialog').waitFor();
	await back();
	await page.locator('dialog').waitFor({ state: 'detached' });
	const secondRowBox = await page.locator('.profile .row').nth(1).boundingBox();
	assert.ok(secondRowBox);
	await page.locator('.profile .row').first().tap();
	await page.locator('dialog').waitFor();
	await page.touchscreen.tap(secondRowBox.x + secondRowBox.width / 2, secondRowBox.y + secondRowBox.height / 2);
	await page.locator('dialog').waitFor({ state: 'detached' });
	await settle();
	assert.equal(await page.locator('dialog').count(), 0);
	await current('Profile');
	for (const name of ['Insights', 'Log', 'Calendar', 'Cycle']) {
		await back();
		await current(name);
		if (name === 'Log') assert.equal(await page.locator('textarea').inputValue(), 'Unsaved draft');
	}
	await close();
}

async function onboarding(browser, url) {
	const { page, back, close } = await openApp(browser, url, { setup: true });
	await page.locator('footer .primary').tap();
	await page.getByRole('progressbar').waitFor();
	await back();
	await page.locator('.welcome').waitFor();
	await page.locator('header .link').tap();
	await page.locator('input[type=email]').fill('test@example.test');
	await page.locator('form button').tap();
	await page.locator('input[autocomplete="one-time-code"]').waitFor();
	await back();
	assert.equal(await page.locator('input[type=email]').inputValue(), 'test@example.test');
	await back();
	await page.locator('.welcome').waitFor();
	await close();
}

const browser = await chromium.launch();
let server;
try {
	server = await preview({ preview: { host: '127.0.0.1', port: 0 } });
	const url = server.resolvedUrls.local[0];
	await tracking(browser, url, { width: 320 });
	await tracking(browser, url, { width: 412, rtl: true });
	await tracking(browser, url, { width: 360, android: false });
	await onboarding(browser, url);
	console.log('Passed mobile navigation, swipe, Back, draft retention and year rollover checks.');
} finally {
	await browser.close();
	await server?.close();
}
