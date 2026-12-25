import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { preview } from 'vite';

// Exercise partner onboarding, invite redemption, scope-gated editing, undo, check-in, and couple identity UI.
function mockPartnerCore({ mode, canEdit, pregnancy, invite }) {
	const ownerProfile = { display_name: 'Maya', birth_date: null, avatar: 'rose', photo: null };
	const partnerProfile = { display_name: 'Sam', birth_date: null, avatar: 'sky', photo: null };
	let me = {
		id: mode === 'partner' ? 'partner-1' : 'owner-1',
		locale: 'en',
		timezone: 'UTC',
		units: { temperature: 'c' },
		profile: mode === 'partner' ? structuredClone(partnerProfile) : structuredClone(ownerProfile)
	};
	let scopes = canEdit
		? ['period_dates', 'edit_periods', 'predictions', ...(pregnancy ? ['pregnancy'] : [])]
		: ['period_dates', 'predictions', ...(pregnancy ? ['pregnancy'] : [])];
	let periods = [{ target: { id: 'p-1', version: 1 }, start: '2026-12-01', end: '2026-12-05' }];
	let edits = [];
	let checkIn = null;
	let revoked = false;
	let pendingInvite = invite || null;
	let reminderAt = 0;

	window.calls = [];
	window.isTauri = true;
	window.__TAURI_INTERNALS__ = {
		invoke: async (command, args) => {
			window.calls.push(command);
			switch (command) {
				case 'get_lock_status':
					return { enabled: false };
				case 'get_discreet_status':
					return { secureScreen: false, icon: 'default' };
				case 'launch_state':
					return {
						signedIn: mode !== 'cold-invite',
						guest: false,
						lifeStage: mode === 'owner' ? 'period' : null,
						hasData: mode === 'owner',
						locked: false
					};
				case 'take_partner_invite': {
					const token = pendingInvite;
					pendingInvite = null;
					return token;
				}
				case 'sign_in_with_google':
					if (mode === 'cold-invite') {
						mode = 'partner';
						me.id = 'partner-1';
						me.profile = structuredClone(partnerProfile);
					}
					return undefined;
				case 'get_me':
					return structuredClone(me);
				case 'save_settings':
					me = { ...me, ...JSON.parse(JSON.stringify(args.patch)) };
					if (mode === 'partner') Object.assign(partnerProfile, me.profile);
					else Object.assign(ownerProfile, me.profile);
					return undefined;
				case 'google_photo_available':
					return false;
				case 'sync':
					return undefined;
				case 'get_tracking':
					return {
						me: structuredClone(me),
						today: '2026-12-25',
						current_mode: 'period',
						prediction: 'Empty',
						cycles: [],
						logs: [],
						bbt: [],
						tests: [],
						life_stages: [],
						symptom_by_phase: [],
						insights: { history: [], regularity: null },
						catalog: null
					};
				case 'list_shares':
					if (revoked) return { owned: [], received: [], pending_invites: [], edits: [], check_ins: [] };
					return {
						owned:
							mode === 'owner'
								? [
										{
											id: 'grant-1',
											owner_id: 'owner-1',
											partner_id: 'partner-1',
											scopes,
											created_at: 1798000000,
											partner: {
												display_name: partnerProfile.display_name,
												avatar: partnerProfile.avatar,
												photo: partnerProfile.photo
											}
										}
									]
								: [],
						received:
							mode === 'partner'
								? [
										{
											id: 'grant-1',
											owner_id: 'owner-1',
											partner_id: 'partner-1',
											scopes,
											created_at: 1798000000,
											partner: {
												display_name: ownerProfile.display_name,
												avatar: ownerProfile.avatar,
												photo: ownerProfile.photo
											}
										}
									]
								: [],
						pending_invites: [],
						edits,
						check_ins: checkIn ? [checkIn] : []
					};
				case 'create_share_invite':
					return {
						id: 'inv-1',
						token: 'tok-abc',
						invite_url: 'cyqle://invite/tok-abc',
						scopes: args.scopes,
						expires_at: 1798200000
					};
				case 'redeem_share_invite':
					mode = 'partner';
					me.id = 'partner-1';
					me.profile = structuredClone(partnerProfile);
					return {
						id: 'grant-1',
						owner_id: 'owner-1',
						partner_id: 'partner-1',
						scopes,
						created_at: 1798000000,
						partner: {
							display_name: ownerProfile.display_name,
							avatar: ownerProfile.avatar,
							photo: ownerProfile.photo
						}
					};
				case 'update_share_scopes':
					scopes = args.scopes;
					return {
						id: 'grant-1',
						owner_id: 'owner-1',
						partner_id: 'partner-1',
						scopes,
						created_at: 1798000000,
						partner: {
							display_name: partnerProfile.display_name,
							avatar: partnerProfile.avatar,
							photo: partnerProfile.photo
						}
					};
				case 'revoke_share':
					revoked = true;
					return undefined;
				case 'get_partner_summary':
					if (revoked) throw { kind: 'api', message: 'Share Not Found' };
					return {
						owner_id: 'owner-1',
						owner: {
							display_name: ownerProfile.display_name,
							avatar: ownerProfile.avatar,
							photo: ownerProfile.photo
						},
						scopes,
						as_of: '2026-12-25',
						edits,
						check_in: checkIn,
						periods: scopes.includes('period_dates')
							? periods.map((p) => ({
									start: p.start,
									end: p.end,
									...(scopes.includes('edit_periods') ? { target: p.target } : {})
								}))
							: undefined,
						cycle_day: scopes.includes('predictions') && !pregnancy ? 25 : undefined,
						next_period:
							scopes.includes('predictions') && !pregnancy
								? { start: '2026-12-29', range: ['2026-12-27', '2026-12-31'], confidence: 'Medium', irregular: false }
								: undefined,
						pregnancy: scopes.includes('pregnancy') && pregnancy
							? { due_date: '2027-07-08', gestational_age_days: 84 }
							: undefined
					};
				case 'share_action': {
					const body = args.body;
					if (body.action === 'save_period') {
						if (!scopes.includes('edit_periods')) throw { kind: 'api', message: 'Share Not Found' };
						const prev = periods[0];
						periods = [{ target: { id: 'p-1', version: 2 }, start: body.start, end: body.end }];
						edits = [
							{
								id: 'edit-1',
								grant_id: 'grant-1',
								previous: { start: prev.start, end: prev.end },
								period: { start: body.start, end: body.end },
								created_at: 1798180000,
								undone: false,
								can_undo: mode === 'owner'
							}
						];
					} else if (body.action === 'undo') {
						edits = edits.map((e) => (e.id === body.edit_id ? { ...e, undone: true, can_undo: false } : e));
					} else if (body.action === 'check_in') {
						checkIn = { grant_id: 'grant-1', sent_at: Math.floor(Date.now() / 1000), acknowledged: false };
					} else if (body.action === 'acknowledge') {
						if (checkIn) checkIn = { ...checkIn, acknowledged: true };
					}
					return undefined;
				}
				case 'partner_reminder':
					if (args.enabled === true) reminderAt = Date.now() + 86400000;
					if (args.enabled === false) reminderAt = 0;
					return reminderAt;
				default:
					return undefined;
			}
		}
	};
}

async function checkNoOverflow(page) {
	const ok = await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1);
	assert.ok(ok, `Horizontal overflow detected at ${page.viewportSize().width}px`);
}

async function runColdInvite(browser, url) {
	const page = await browser.newPage({ viewport: { width: 320, height: 720 }, hasTouch: true, isMobile: true });
	page.setDefaultTimeout(6000);
	const errors = [];
	page.on('pageerror', (e) => errors.push(e.message));
	await page.addInitScript(mockPartnerCore, {
		mode: 'cold-invite',
		canEdit: true,
		pregnancy: false,
		invite: 'cyqle://invite/tok-abc'
	});
	await page.goto(url);
	await page.getByRole('heading', { name: 'Partner sign-in' }).waitFor();
	await checkNoOverflow(page);
	await page.getByRole('button', { name: 'Continue with Google' }).tap();
	await page.getByRole('heading', { name: 'Connect with your partner' }).waitFor();
	await page.getByText('Invite ready').waitFor();
	await page.getByRole('button', { name: 'Accept invite' }).tap();
	await page.getByText('Sam & Maya').waitFor();
	await page.getByRole('button', { name: 'Edit your name and photo' }).tap();
	await page.getByLabel('Display name').fill('Samuel');
	await page.getByRole('button', { name: 'Save name and photo' }).tap();
	await page.getByText('Samuel & Maya').waitFor();
	await checkNoOverflow(page);
	await page.getByRole('button', { name: 'Edit', exact: true }).first().tap();
	await page.getByLabel('First day').fill('2026-12-02');
	await page.getByRole('button', { name: 'Save dates' }).tap();
	await page.getByText('Your edits').waitFor();
	await page.getByRole('button', { name: 'Send check-in' }).tap();
	await page.getByText('Sent “Thinking of you. Can I help today?”').waitFor();
	await page.getByRole('button', { name: 'Remind me tomorrow at 9 AM' }).tap();
	await page.getByRole('button', { name: 'Cancel check-in reminder' }).waitFor();
	await page.getByRole('button', { name: 'Disconnect' }).tap();
	await page.getByRole('button', { name: 'Confirm disconnect' }).tap();
	await page.getByRole('heading', { name: 'Connect with your partner' }).waitFor();
	assert.deepEqual(errors, []);
	await page.close();
}

async function runOwnerAndPregnancy(browser, url) {
	const page = await browser.newPage({
		viewport: { width: 412, height: 860 },
		hasTouch: true,
		isMobile: true,
		colorScheme: 'dark',
		reducedMotion: 'reduce'
	});
	page.setDefaultTimeout(6000);
	const errors = [];
	page.on('pageerror', (e) => errors.push(e.message));
	await page.addInitScript(mockPartnerCore, { mode: 'owner', canEdit: true, pregnancy: true, invite: null });
	await page.goto(url);
	await page.getByRole('button', { name: 'Profile' }).tap();
	await page.getByRole('button', { name: /Partner sharing/ }).tap();
	await page.getByText('Maya & Sam').waitFor();
	await checkNoOverflow(page);
	await page.getByRole('button', { name: 'Edit your name and photo' }).tap();
	await page.getByLabel('Display name').fill('Maya L.');
	await page.getByRole('button', { name: 'Save name and photo' }).tap();
	await page.getByText('Maya L. & Sam').waitFor();
	await page.getByRole('button', { name: 'Create single-use invite link' }).tap();
	await page.getByText('cyqle://invite/tok-abc').waitFor();
	assert.deepEqual(errors, []);
	await page.close();
}

const browser = await chromium.launch();
let server;
try {
	server = await preview({ preview: { host: '127.0.0.1', port: 0 } });
	const url = server.resolvedUrls.local[0];
	await runColdInvite(browser, url);
	await runOwnerAndPregnancy(browser, url);
	console.log('Passed partner onboarding, invite redemption, couple identity, editing, check-in, reminder, and disconnect checks.');
} finally {
	await browser.close();
	await server?.close();
}
