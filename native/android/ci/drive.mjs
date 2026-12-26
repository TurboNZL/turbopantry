// Uses the app on a running emulator the way a person would, with a throwaway server, and checks on that server that it happened.
//   node native/android/ci/drive.mjs <apk> <folder for the pictures>
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { startServer } from '../../test/server.mjs';

const [apk, out] = process.argv.slice(2); const APP = 'turbonzl.turbopantry.android'; mkdirSync(out, { recursive: true });
const adb = (...a) => execFileSync('adb', a, { maxBuffer: 1 << 27 }); const sh = (c) => adb('shell', c).toString(); const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let wrong = 0; const check = (name, ok, more = '') => { if (!ok) wrong++; console.log(ok ? 'CHECK ok   ' : 'CHECK WRONG', name, ok ? '' : more); };
const crashed = () => { const l = adb('logcat', '-d', '-b', 'crash').toString(); if (l.includes(APP)) { console.log(l.split('\n').slice(0, 80).map((x) => `CRASH ${x}`).join('\n')); return true; } return false; };
const shot = (n) => writeFileSync(`${out}/${n}.png`, adb('exec-out', 'screencap', '-p'));
function nodes() { for (let i = 0; i < 4; i++) { try { sh('uiautomator dump /sdcard/ui.xml'); const x = adb('exec-out', 'cat', '/sdcard/ui.xml').toString(); return [...x.matchAll(/<node [^>]*>/g)].map(([n]) => { const g = (k) => (new RegExp(` ${k}="([^"]*)"`).exec(n)?.[1] ?? '').replaceAll('&amp;', '&').replaceAll('&#10;', '\n'); return { t: g('text'), d: g('content-desc'), b: g('bounds').match(/\d+/g)?.map(Number) }; }); } catch { /* the screen was moving */ } } return []; }
const find = (l, all = nodes()) => all.find((n) => n.t === l || n.d === l) ?? all.find((n) => n.t.startsWith(l) || n.d.startsWith(l));
async function tap(l, { hold, wait = 1300, tries = 6 } = {}) { for (let i = 0; i < tries; i++) { const n = find(l); if (n?.b) { const x = (n.b[0] + n.b[2]) >> 1, y = (n.b[1] + n.b[3]) >> 1; sh(hold ? `input swipe ${x} ${y} ${x} ${y} 900` : `input tap ${x} ${y}`); await sleep(wait); return true; } await sleep(900); } shot(`missing-${l.replace(/\W+/g, '-').slice(0, 30)}`); check(`"${l}" is on the screen`, false, nodes().map((n) => n.t || n.d).filter(Boolean).join(' | ').slice(0, 900)); return false; }
const type = async (t) => { for (let i = 0; i < t.length; i += 12) sh(`input text '${t.slice(i, i + 12).replaceAll(' ', '%s')}'`); await sleep(900); };
const enter = async () => { sh('input keyevent 66'); await sleep(1600); }; const back = async () => { sh('input keyevent 4'); await sleep(1300); };
const says = (l) => !!find(l); const soon = async (...all) => { for (let i = 0; i < 8; i++) { const n = nodes(); if (all.every((l) => find(l, n))) return true; await sleep(1200); } return false; };
// brings something further down the page into sight
const seek = async (l) => { for (let i = 0; i < 8; i++) { const n = find(l); if (n?.b && n.b[3] < 2050 && n.b[1] > 300) return true; sh('input swipe 540 1500 540 900 400'); await sleep(900); } return false; }; const top = async () => { for (let i = 0; i < 5; i++) sh('input swipe 540 700 540 1900 120'); await sleep(1200); }; const start = (...a) => adb('shell', 'am', 'start', '-n', `${APP}/app.turbopantry.MainActivity`, ...a);
const down = () => sh('input swipe 540 1700 540 700 350');

const s = await startServer();
try {
  // a kitchen
  const items = {}; for (const [name, more] of Object.entries({ Eggs: { qty: 6 }, 'plain flour': { qty: 750, unit: 'g' }, milk: { qty: 0, minQty: 1, unit: 'l' }, butter: { qty: 250, unit: 'g' }, 'chicken breast': { qty: 1500, unit: 'g' }, 'olive oil': { qty: 1, unit: 'bottle' }, garlic: { qty: 4, unit: 'clove' }, tomatoes: { qty: 0 }, 'long grain rice': { qty: 2, unit: 'kg' }, 'parmesan cheese': { qty: 80, unit: 'g', minQty: 100 } })) items[name] = (await s.sam('POST', '/api/items', { name, ...more })).id;
  await s.sam('POST', '/api/items', { name: 'Coffee beans', qty: 1, unit: 'bag', essential: true, place: 'Cupboard' });
  for (const [name, qty, unit] of [['Bananas', 6, null], ['bread rolls', 1, 'packet'], ['spinach', 200, 'g']]) await s.sam('POST', '/api/list', { name, qty, unit });
  const ing = (raw, quantity, unit, name, section = null) => ({ raw, quantity, quantityMax: null, unit, name, note: null, section });
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAIAAAACUFjqAAAAEklEQVR4nGP4z8CABzGMSjNgCRYAt8pjnQuW8k0AAAAASUVORK5CYII=', 'base64'); const pic = await (await fetch(`${s.url}/api/images`, { method: 'POST', headers: { authorization: `Bearer ${s.token}` }, body: png })).json();
  const pan = await s.sam('POST', '/api/recipes', { title: 'Sunday pancakes', description: 'Thin ones, for a slow morning.', imageUrl: pic.path, servings: 4, prepMinutes: 5, cookMinutes: 15, totalMinutes: 20, tags: ['breakfast'], notes: 'Rest the batter if there is time.', ingredients: [ing('250 g plain flour', 250, 'g', 'plain flour', 'Batter'), ing('2 eggs', 2, null, 'eggs', 'Batter'), ing('1/2 l milk', 0.5, 'l', 'milk', 'Batter'), ing('50 g butter', 50, 'g', 'butter', 'Pan')], steps: ['Whisk 250 g plain flour, the eggs and the milk until smooth.', 'Rest for 10 minutes.', 'Fry in butter for 2-3 minutes on each side.'] });
  await s.sam('POST', '/api/recipes', { title: 'Garlic chicken with rice', servings: 2, totalMinutes: 45, ingredients: [ing('500 g chicken breast', 500, 'g', 'chicken breast')], steps: ['Bake for 30 minutes.'] });

  adb('install', '-r', apk); sh(`pm grant ${APP} android.permission.POST_NOTIFICATIONS`); adb('logcat', '-c'); sh('cmd uimode night yes'); sh('settings put secure show_ime_with_hard_keyboard 0');
  start(); await sleep(9000); shot('01-connect'); check('it asks for a pairing code', says('Pair with a code'));
  const code = `TP1-${Buffer.from(JSON.stringify({ u: 'http://10.0.2.2:47990', t: s.token })).toString('base64url')}`; start('-a', 'android.intent.action.SEND', '-t', 'text/plain', '--es', 'android.intent.extra.TEXT', code); await sleep(2500); shot('02-pair'); await tap('Connect'); await sleep(3500);
  shot('03-shopping'); check('paired, and on the shopping list', await soon('Bananas', 'Bread Rolls'));
  // shopping
  await tap('More: Bananas'); check('plus', (await s.sam('GET', '/api/list')).find((e) => e.name === 'Bananas').qty === 7);
  await tap('Add: milk'); await type('750 ch'); await sleep(1500); shot('04-typing'); check('750 ch finds the chicken', says('Chicken Breast') && says('750 g'), nodes().map((n) => n.t).filter(Boolean).slice(0, 6).join(' | ')); await enter(); shot('05-plenty'); await tap("Don't change the count"); check('chicken is on the list', (await s.sam('GET', '/api/list')).some((e) => e.name === 'chicken breast' && e.qty === 750));
  await sleep(1500); await tap('Spinach', { wait: 250 }); shot('06-crossing'); await sleep(1800); shot('07-crossed'); check('crossed off, into the pantry', (await s.sam('GET', '/api/items')).find((i) => i.name === 'spinach').qty === 200); await tap('Undo', { tries: 2 }); await sleep(800); check('and undone', (await s.sam('GET', '/api/list')).some((e) => e.name === 'spinach'));
  await tap('Bananas', { hold: true }); shot('08-row-menu'); check('holding a row opens its menu', says('Remove, not bought')); await back();
  await s.alex('POST', '/api/list', { name: 'Birthday candles' }); await sleep(2500); check('what somebody else adds appears by itself', says('Birthday Candles'));
  await tap('Add from the pantry'); shot('09-browse'); check('the pantry to choose from', await soon('Add from the pantry', 'Coffee Beans', 'Garlic')); await tap('Back to the list');
  // pantry
  await tap('Pantry'); await sleep(900); shot('10-pantry'); check('the pantry', await soon('Have', 'Garlic')); await seek('Mark Butter as out'); await tap('Mark Butter as out'); shot('11-out'); check('out, on the server too', (await s.sam('GET', '/api/items')).find((i) => i.name === 'butter').qty === 0); await tap('Undo: Butter is not out'); check('and back', (await s.sam('GET', '/api/items')).find((i) => i.name === 'butter').qty === 250);
  await seek('Eggs: 6'); await tap('Eggs: 6'); await sleep(500); await type('12'); await enter(); check('the keyboard goes away after an amount', !/mInputShown=true/.test(sh('dumpsys input_method'))); check('a typed amount', (await s.sam('GET', '/api/items')).find((i) => i.name === 'Eggs').qty === 12); shot('12-typed');
  await seek('Plain Flour'); await tap('Plain Flour'); await sleep(900); shot('13-item'); await tap('All settings'); await sleep(900); shot('14-item-all'); sh('input swipe 540 1700 540 1000 300'); await sleep(900); shot('14-item-more'); await tap('Flour & baking'); await sleep(900); shot('14-item-groups'); await back(); await tap('Save'); await sleep(900); check('the sheet has gone', !says('How is it counted?'));
  // recipes
  await tap('Recipes'); await sleep(1500); shot('15-recipes'); await tap('Sunday pancakes'); await sleep(2200); shot('16-recipe'); check('the recipe', says('Add 1 to the list') || says('Add 2 to the list')); down(); await sleep(1200); shot('17-recipe-method'); await tap('More: servings', { tries: 1 });
  await tap('I cooked this'); await sleep(800); shot('18-cooked'); await tap('Update'); await sleep(1500); shot('19-cooked-done'); check('cooked: the flour went down', (await s.sam('GET', '/api/items')).find((i) => i.name === 'plain flour').qty < 750); await tap('Undo'); await sleep(1200); check('and came back', (await s.sam('GET', '/api/items')).find((i) => i.name === 'plain flour').qty === 750);
  await tap('Cook it'); await sleep(1500); shot('20-cooking'); { await seek('Rest for'); const n = find('Rest for'); if (n) { sh(`input tap ${n.b[0] + (n.b[2] - n.b[0]) * 0.5 | 0} ${n.b[1] + 40}`); await sleep(2500); shot('20-timer'); check('a time in a step starts a timer', says('Stop the timer')); await tap('Stop the timer'); } } await tap('Next'); await sleep(1200); shot('21-cooking-next'); check('step 2', says('Step 2 of 3')); check('the screen stays on', /mHoldScreenWindow=(?!null)\S/.test(sh('dumpsys window')) || /KEEP_SCREEN_ON/.test(sh('dumpsys window windows'))); await back(); await tap('More', { tries: 2 }); shot('22-recipe-menu'); await back(); await back();
  await tap('Add a recipe'); shot('23-add'); await tap('Write one'); await sleep(1200); shot('24-write'); await back();
  // settings and the styles
  await tap('Settings'); await sleep(1500); shot('25-settings'); for (const st of ['Expressive', 'Groove', 'Jam', 'Play', 'Wired', 'Liquid Glass']) { await tap(st); await sleep(700); const n = st.toLowerCase().replace(' ', '-'); shot(`26-style-${n}`); await tap('Pantry'); await sleep(900); shot(`27-pantry-${n}`); await tap('Shopping'); await sleep(900); shot(`28-shopping-${n}`); await tap('Settings'); await sleep(900); }
  await tap('Items'); await sleep(800); shot('29-items'); await tap('Stores'); await sleep(900); await tap('Name'); await type('Corner shop'); shot('29-stores'); await back(); await tap('Add it'); await sleep(1500); await tap('Corner shop'); await sleep(1200); shot('29-store-order'); check('a store to order', says('Vegetables earlier')); await tap('Vegetables earlier'); check('its order is kept', (await s.sam('GET', '/api/stores'))[0]?.order[0] === 'Vegetables'); await tap('Done');
  await tap('Server'); await sleep(900); shot('30-server'); check('who and where', await soon('http://10.0.2.2:47990'));
  // light, then a restart without a server
  sh('cmd uimode night no'); await sleep(2000); await tap('Shopping'); await sleep(1200); shot('31-light'); sh('cmd uimode night yes'); await s.down(); sh(`am force-stop ${APP}`); start(); await sleep(6000); shot('32-no-server'); check('the list is there without a server', await soon('Bananas', 'The server could not')); shot('32-no-server'); await s.up(); await sleep(1500); sh('input keyevent 3'); await sleep(1500); start(); await sleep(6000); check('and it recovers', says('Bananas') && !says('The server could not'));
  // sharing a text from another app
  start('-a', 'android.intent.action.SEND', '-t', 'text/plain', '--es', 'android.intent.extra.TEXT', "'Ingredients: 200 g pasta'"); await sleep(3500); shot('33-shared'); check('a shared text opens the import', says('Import a recipe'));
  console.log(sh(`dumpsys meminfo ${APP}`).split('\n').find((l) => /TOTAL PSS/.test(l))); console.log(sh(`dumpsys gfxinfo ${APP}`).split('\n').filter((l) => /Total frames|Janky frames:|50th|90th/.test(l)).join(' | '));
} catch (e) { console.log(e.stack); wrong++; shot('stopped'); } finally { if (crashed()) wrong++; await s.end(); }
console.log(wrong ? `${wrong} wrong` : 'all right'); process.exit(wrong ? 1 : 0);
