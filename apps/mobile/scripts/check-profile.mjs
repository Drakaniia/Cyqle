import assert from 'node:assert/strict';
import { Buffer } from 'node:buffer';
import { chromium } from 'playwright';
import { preview } from 'vite';

// Exercise the built app against a local stand-in for Tauri. No real account or photos.
function mockCore({ signedIn, offline }) {
	const guest = { id: 'guest', locale: 'en', timezone: 'UTC', units: { temperature: 'c' } };
	const account = {
		...guest, id: 'account',
		profile: { display_name: 'Account name', birth_date: null, avatar: 'mint', photo: null }
	};
	let me = signedIn ? account : guest;
	let reminders = [];
	window.commands = [];
	window.isTauri = true;
	window.__TAURI_INTERNALS__ = {
		invoke: async (command, args) => {
			window.commands.push(command);
			switch (command) {
				case 'get_lock_status': return { enabled: false };
				case 'get_discreet_status': return { secureScreen: false, icon: 'default' };
				case 'launch_state': return { signedIn, guest: !signedIn, lifeStage: 'period' };
				case 'get_me': return structuredClone(me);
				case 'pick_backup': return 'CYQLE/1/plain\nexample';
				case 'export_backup': return args.password === null;
				case 'import_backup':
					if (args.confirmOwner !== null) {
						if (args.confirmOwner !== me.id) throw new Error('Wrong backup owner');
						window.restored = true;
					}
					return {
						owner: me.id, created_at: '2025-04-01T00:00:00Z', periods: 2, daily_logs: 3,
						temperatures: 0, tests: 1, stages: 1, pregnancies: 0, typical_length: 28
					};
				case 'get_tracking': return {
					me: structuredClone(me), today: '2026-12-25', current_mode: 'period', prediction: 'Empty',
					cycles: [], logs: [], bbt: [], tests: [], life_stages: [], symptom_by_phase: [],
					insights: { history: [], regularity: null }, catalog: null
				};
				case 'sync':
					if (offline) throw { kind: 'offline' };
					if (signedIn) me = account;
					break;
				case 'save_settings':
					if (signedIn !== Boolean(args.original)) throw new Error('Wrong profile scope');
					if (window.failSave) {
						window.originalName = args.original.profile.display_name;
						account.profile.display_name = 'Changed elsewhere';
						throw { kind: 'api', message: 'Precondition Failed' };
					}
					Object.assign(me, JSON.parse(JSON.stringify(args.patch)));
					break;
				case 'get_reminders': return { reminders, discreetNotifications: false, permissionGranted: true };
				case 'save_reminders': reminders = args.items; break;
				case 'list_sessions': return [];
				case 'sign_in_with_google': signedIn = true; break;
				case 'google_photo_available': return false;
			}
		}
	};
}

async function run(browser, url, options) {
	const page = await browser.newPage({
		viewport: { width: options.width, height: 720 }, hasTouch: true, isMobile: true,
		colorScheme: options.dark ? 'dark' : 'light', reducedMotion: options.dark ? 'reduce' : 'no-preference'
	});
	page.setDefaultTimeout(6000);
	const errors = [];
	page.on('pageerror', error => errors.push(error.message));
	await page.addInitScript(mockCore, options);
	await page.goto(url);
	const button = (name) => page.getByRole('button', { name, exact: typeof name === 'string' });
	const dialog = page.getByRole('dialog');
	const closed = () => dialog.waitFor({ state: 'detached' });
	const open = async (name) => {
		await button(name).tap();
		await dialog.waitFor();
	};
	const save = async (name = 'Save settings') => {
		await button(name).tap();
		await closed();
	};
	const back = async () => {
		await page.evaluate(() => window.dispatchEvent(new Event('cyqle-back', { cancelable: true })));
		await closed();
	};
	const calls = () => page.evaluate(() => window.commands);
	const fits = async () => {
		assert.ok(await page.locator('dialog .body, .profile').evaluateAll(elements =>
			elements.every(el => el.scrollWidth <= el.clientWidth + 1)));
	};

	await button('Profile').tap();
	await button('Edit profile').waitFor();
	await fits();
	await open(/Backup and restore/);
	await button('Export backup').tap();
	assert.ok(await button('Save protected backup').isDisabled());
	await dialog.getByLabel('Backup password').fill('test password');
	await dialog.getByLabel('Confirm password').fill('test password');
	assert.ok(await button('Save protected backup').isEnabled());
	await dialog.getByRole('checkbox').uncheck();
	await dialog.getByRole('alert').waitFor();
	await button('Save without encryption').tap();
	await dialog.getByText('Backup saved.').waitFor();
	if (options.signedIn && options.offline) {
		assert.ok(await button('Import .cyqle file').isDisabled());
	} else {
		await button('Import .cyqle file').tap();
		await dialog.getByText('28 days').waitFor();
		await fits();
		await button('Cancel').tap();
		assert.ok(!await page.evaluate(() => window.restored));
		await button('Import .cyqle file').tap();
		await button('Replace all tracking data').tap();
		await dialog.getByText('Tracking data restored.').waitFor();
		assert.ok(await page.evaluate(() => window.restored));
	}
	await back();
	await open(/Privacy and data/);
	await dialog.getByText('Diagnostics').waitFor();
	assert.equal(await dialog.getByText('Delete account', { exact: true }).count(), +options.signedIn);
	assert.equal((await calls()).includes('list_sessions'), options.signedIn && !options.offline);
	await back();
	await open('Edit profile');
	const display = page.getByLabel('Display name');
	if (options.signedIn && options.offline) {
		await dialog.getByText(/Connect to the internet/).waitFor();
		assert.ok(await button('Save profile').isDisabled());
		await back();
	} else if (options.signedIn) {
		await display.fill('Editing');
		await page.evaluate(() => { window.failSave = true; });
		await button('Save profile').tap();
		await dialog.getByRole('alert').waitFor();
		assert.equal(await display.inputValue(), 'Editing');
		await back();
		await open('Edit profile');
		assert.equal(await display.inputValue(), 'Changed elsewhere');
		assert.equal(await page.evaluate(() => window.originalName), 'Account name');
		await page.evaluate(() => { window.failSave = false; });
		await display.fill('Updated account');
		await save('Save profile');
		await open('Edit profile');
		assert.equal(await display.inputValue(), 'Updated account');
		await back();
	} else {
		await display.fill('  Guest name  ');
		const date = page.getByLabel(/Birth date/);
		await date.fill('2026-12-26');
		await button('Save profile').tap();
		assert.ok(await date.evaluate(input => input.validity.rangeOverflow));
		await date.fill('2000-02-29');
		await button('rose flower').tap();
		const file = dialog.locator('input[type=file]');
		await file.setInputFiles({ name: 'bad.png', mimeType: 'image/png', buffer: Buffer.from('invalid') });
		await dialog.getByRole('alert').waitFor();
		const png = await page.evaluate(() => {
			const canvas = document.createElement('canvas');
			canvas.getContext('2d').fillRect(0, 0, 300, 150);
			return canvas.toDataURL().split(',')[1];
		});
		await file.setInputFiles({ name: 'sample.png', mimeType: 'image/png', buffer: Buffer.from(png, 'base64') });
		await button('Remove photo').waitFor();
		await fits();
		await save('Save profile');
		await page.locator('.profile').getByText('Guest name').waitFor();
		const image = page.locator('.account img');
		await image.evaluate(img => img.decode());
		assert.deepEqual(await image.evaluate(img => [img.naturalWidth, img.naturalHeight]), [256, 256]);
		await open('Edit profile');
		assert.equal(await date.inputValue(), '2000-02-29');
		await button('Remove photo').tap();
		await save('Save profile');
		assert.equal(await image.count(), 0);

		await open(/Cycle settings/);
		const length = dialog.getByLabel('Typical cycle length');
		await length.fill('17');
		assert.ok(await button('Save settings').isDisabled());
		await length.fill('29');
		await button('°F').tap();
		await dialog.getByLabel('Luteal phase length').selectOption('12');
		await save();
		await open(/Cycle settings.*29 days.*°F/);
		assert.equal(await length.inputValue(), '29');
		assert.equal(await dialog.getByLabel('Luteal phase length').inputValue(), '12');
		await length.fill('');
		await dialog.getByLabel('Luteal phase length').selectOption('');
		await save();
		await button(/Cycle settings.*Automatic/).waitFor();

		await open(/Language and region/);
		await dialog.getByLabel('Date and number format').selectOption('de-DE');
		await dialog.getByRole('combobox', { name: 'Time zone', exact: true }).selectOption('Asia/Manila');
		await dialog.getByText('28,5 days').waitFor();
		await fits();
		await save();
		assert.equal(await page.locator('html').getAttribute('lang'), 'en');
		await button(/Language and region.*Manila/).waitFor();
		await open(/Reminders/);
		await dialog.getByLabel('Custom daily reminder').check();
		await save('Save reminders');
		await open(/Reminders/);
		assert.ok(await dialog.getByLabel('Custom daily reminder').isChecked());
		await back();
		await open(/Partner sharing/);
		assert.equal((await calls()).includes('list_shares'), false);
		await back();

		if (!options.offline) {
			const writes = async () => (await calls()).filter(c => c === 'save_settings').length;
			const count = await writes();
			await button('Sign in').tap();
			await button('Continue with Google').tap();
			await button('Keep account profile').waitFor();
			assert.equal(await writes(), count);
			assert.ok(await button('Keep account profile').evaluate(b => b.classList.contains('primary')));
			if (options.transfer) await save('Copy guest details');
			else await back();
			assert.equal(await writes(), count + Number(options.transfer));
			await button('Profile').tap();
			await page.locator('.account').getByText(options.transfer ? 'Guest name' : 'Account name').waitFor();
		}
	}
	assert.deepEqual(errors, []);
	await page.close();
}

const browser = await chromium.launch();
let server;
try {
	server = await preview({ preview: { host: '127.0.0.1', port: 0 } });
	const url = server.resolvedUrls.local[0];
	await run(browser, url, { width: 320, signedIn: false, transfer: false });
	await run(browser, url, { width: 412, signedIn: false, transfer: true, dark: true });
	await run(browser, url, { width: 390, signedIn: false, offline: true });
	await run(browser, url, { width: 390, signedIn: true, offline: true });
	await run(browser, url, { width: 390, signedIn: true, offline: false });
	console.log('Passed profile, photo, regional format, cycle, reminder, privacy and transfer checks.');
} finally {
	await browser.close();
	await server?.close();
}
