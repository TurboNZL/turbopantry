import { readFileSync } from 'node:fs';
// The core against the real server: this file does what the phone does (sends the requests, keeps what is to be kept) and nothing else.
//   cargo build --example ask && node --test test/live.test.mjs
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { createInterface } from 'node:readline';
import { after, afterEach, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { startServer } from './server.mjs';

let s; const phones = new Set(); before(async () => { s = await startServer(); }); after(() => s.end()); afterEach(() => { for (const p of phones) p.end(); phones.clear(); });

class Phone {
  constructor(kept = {}) {
    phones.add(this);
    this.kept = kept; this.said = []; this.other = []; this.clock = Date.now() - 7_200_000; this.waiting = []; this.flying = 0; this.queue = Promise.resolve();
    this.core = spawn(fileURLToPath(new URL('../target/debug/examples/ask', import.meta.url)), { stdio: ['pipe', 'pipe', 'inherit'] });
    createInterface({ input: this.core.stdout }).on('line', (l) => this.waiting.shift()(JSON.parse(l)));
  }
  ask(name, args = {}) { return new Promise((r) => { this.waiting.push(r); this.core.stdin.write(`${JSON.stringify([name, { now: this.clock, offset: 780, ...args }])}\n`); }); }
  async do(name, args) { for (const d of (await this.ask(name, args)).deeds) this.deed(d); }
  deed(d) {
    if (d.do === 'keep') { if (d.value === null) delete this.kept[d.key]; else this.kept[d.key] = d.value; }
    else if (d.do === 'say') this.said.push(d);
    else if (d.do === 'request') { this.flying++; const go = async () => { let status = 0, body = ''; try { const r = await fetch(d.url, { method: d.method, headers: { ...d.headers, ...(d.body ? { 'content-type': 'application/json' } : {}) }, body: d.body ?? undefined, redirect: 'manual' }); status = r.status; body = await r.text(); } catch { /* no connection */ } await this.do('answer', { id: d.id, status, body }); this.flying--; }; if (d.turn) this.queue = this.queue.then(go); else void go(); }
    else this.other.push(d);
  }
  async rest() { do { await new Promise((r) => setTimeout(r, 15)); } while (this.flying); }
  /** Does it and waits until everything has settled. */
  async act(act, of, value, fields) { await this.do('act', { act, of, value, fields }); await this.rest(); return this.see(); }
  async see() { const w = await this.ask('screen'); return Object.assign(w, { parts: w.screen.sections.flatMap((x) => x.parts), line: (t) => w.screen.sections.flatMap((x) => x.parts).find((p) => p.part === 'line' && p.title === t) }); }
  /** Uses an action as it stands on the screen. */
  use(a, value, fields) { assert.ok(a, 'it is on the screen'); return this.act(a.act, a.of, value, fields); }
  async type(t) { await this.act('find', undefined, t); return this.see(); }
  heard() { return this.said.splice(0).map((d) => d.text); }
  end() { this.core.kill(); }
}
const pair = (url, token) => `TP1-${Buffer.from(JSON.stringify({ u: url, t: token })).toString('base64url')}`;
async function phone() { const p = new Phone(); await p.do('start', { kept: {} }); await p.act('pair', undefined, undefined, { code: pair(s.url, s.token) }); let w = await p.see(); assert.equal(w.screen.join.step, 'done'); assert.equal(w.screen.join.found, 'Your kitchen'); await p.act('entered', undefined, 'play'); p.heard(); return p; }

const plain = (j) => { for (const t of [j.line, ...j.how, j.why, j.fix]) assert.doesNotMatch(t ?? '', /token|server is|client id|cloudflare|https?:|TP1-/i, t); }; // what everybody sees needs no explaining

test('pairing: a wrong code, a wrong sign-in, going back, and the right one', async () => {
  const p = new Phone(); await p.do('start', { kept: {} }); let w = await p.see(); assert.equal(w.key, 'connect'); assert.deepEqual(w.tabs, []); assert.equal(w.screen.join.step, 'welcome'); plain(w.screen.join);
  assert.match((await p.ask('code', { text: 'nonsense' })).wrong, /not a TurboPantry code/); assert.equal((await p.ask('code', { text: pair(s.url, s.token) })).wrong, null); assert.match((await p.ask('code', { text: pair('', 'x') })).wrong, /missing/); assert.match((await p.ask('code', { text: pair(s.url, s.token).slice(0, 30) })).wrong, /isn't complete/);
  // the camera read something else
  await p.do('link', { text: 'https://example.org/menu', scanned: true }); w = await p.see(); assert.equal(w.screen.join.step, 'failed'); assert.equal(w.screen.join.fix, 'Scan again'); await p.do('back'); w = await p.see(); assert.equal(w.screen.join.step, 'welcome');
  await p.do('link', { text: pair(s.url, 'wrong'), scanned: true }); await p.rest(); w = await p.see(); assert.match(w.screen.join.why, /doesn't work any more/); assert.match(w.screen.join.detail, /does not know this sign-in/); assert.equal(w.screen.join.help.act, 'scan'); plain(w.screen.join); assert.equal(p.kept.server, undefined);
  await p.act('stay'); w = await p.act('signIn', undefined, undefined, { address: 'nonsense', token: '' }); assert.equal(w.screen.join.step, 'welcome'); assert.ok(w.screen.join.other.some((x) => x.tone === 'bad'));
  w = await p.act('signIn', undefined, undefined, { address: 'http://127.0.0.1:1', token: 'x' }); assert.match(w.screen.join.why, /on the wifi at home/); assert.match(w.screen.join.detail, /Nothing answered at http:\/\/127\.0\.0\.1:1/); plain(w.screen.join); w = await p.use(w.screen.join.help); assert.equal(w.screen.join.step, 'failed', 'tried again');
  // a code somebody sent is asked about first; one that was scanned here is not
  await p.act('stay'); await p.do('link', { text: pair(s.url, s.token) }); w = await p.see(); assert.match(w.screen.sheet.parts[0].text, /127\.0\.0\.1/); assert.equal(p.kept.server, undefined); await p.act('close');
  await p.do('link', { text: pair(s.url, s.token), scanned: true }); w = await p.see(); assert.equal(w.screen.join.step, 'working'); await p.rest(); w = await p.see(); assert.equal(w.screen.join.step, 'done'); assert.equal(p.kept.server.url, s.url); w = await p.act('entered', undefined, 'groove'); assert.equal(w.key, 'shop'); assert.equal(p.kept.look.style, 'groove'); assert.equal(p.kept.user, 'Sam'); assert.ok(p.other.some((d) => d.do === 'listen'));
  // another code while connected: a failure leaves everything as it was
  await p.do('link', { text: pair(s.url, 'wrong'), scanned: true }); w = await p.see(); assert.ok(w.screen.sheet, 'it asks'); w = await p.act('connect'); assert.equal(w.screen.join.step, 'failed'); await p.do('back'); w = await p.see(); assert.equal(w.key, 'shop'); assert.equal(p.kept.server.token, s.token); p.end();
});

test('what stands in the way of connecting is said', async () => {
  let mode; const seen = []; const fake = createServer((q, r) => { seen.push(q.url); const json = (c, b) => { r.writeHead(c, { 'content-type': 'application/json' }); r.end(JSON.stringify(b)); };
    if (mode === 'access') { r.writeHead(302, { location: 'https://team.cloudflareaccess.com/login' }); return r.end('<html>'); } if (mode === 'page') return r.end('<html>'); if (mode === 'other') return json(200, { ok: true, name: 'TurboKeep' }); if (mode === 'broken') return json(500, { error: 'no such table' });
    json(q.url === '/api/health' ? 200 : 401, q.url === '/api/health' ? { ok: true, name: 'TurboPantry', version: mode, features: mode === 'old' ? undefined : ['kitchen'] } : { error: 'Wrong or missing token' }); });
  await new Promise((r) => fake.listen(0, '127.0.0.1', r)); const url = `http://127.0.0.1:${fake.address().port}`;
  const first = async (m, access = {}) => { mode = m; seen.length = 0; const p = new Phone(); await p.do('start', { kept: {} }); const w = await p.act('signIn', undefined, undefined, { address: url, token: 'x', ...access }); assert.equal(w.key, 'connect'); const j = w.screen.join; assert.equal(j.step, 'failed'); plain(j); return j; };
  let j = await first('access'); assert.match(j.detail, /no service token in it/); assert.equal(j.help.act, 'scan'); j = await first('access', { accessId: 'a', accessSecret: 'b' }); assert.match(j.detail, /refused the service token/); assert.match((await first('page')).detail, /not TurboPantry/); assert.match((await first('other')).why, /something else/); assert.equal((await first('broken')).help.act, 'retry');
  j = await first('old'); assert.match(j.why, /needs an update first/); assert.match(j.detail, /scripts\/update\.sh/); assert.deepEqual(seen, ['/api/health']); assert.match((await first('v2026.12.6')).why, /doesn't work any more/); fake.close();
});

const DAY = 86_400_000; const item = async (n) => (await s.sam('GET', '/api/items')).find((i) => i.name.toLowerCase() === n.toLowerCase()); const list = () => s.sam('GET', '/api/list'); const clear = async () => { for (const e of await list()) await s.sam('DELETE', `/api/list/${e.id}`); };
const why = async (p, name) => { const w = await p.act('thing', (await item(name)).id); const text = w.screen.sheet.parts[0].text; await p.act('close'); return text; };
const heads = (w) => w.screen.sections.filter((x) => x.set === 'lines').map((x) => x.title); const field = (w, id) => w.screen.sheet.parts.find((x) => x.field?.id === id).field;

test('a first start, and a whole shop from the list to the kitchen', async () => {
  const p = await phone(); let w = await p.see(); assert.deepEqual(w.tabs.map((t) => t.label), ['Shop', 'Cook', 'Settings']); assert.equal(w.screen.sections[0].title, 'Often on a list'); w = await p.use(w.parts[0].buttons[0].act); assert.deepEqual(p.heard(), ['Milk is on the list']); assert.ok(w.line('Milk')); assert.equal(w.line('Milk').value, undefined, 'no amount nobody asked for'); const often = w.screen.sections.find((x) => x.id === 'often'); assert.equal(often.parts[0].buttons[0].label, 'Bread', 'the other offers stay, without the milk');
  await p.act('paste'); w = await p.act('savePaste', undefined, undefined, { lines: '- 500 g beef mince\nBread\n\n6 eggs\n☐ Bananas\nDish soap' }); assert.deepEqual(p.heard(), ['5 on the list']); assert.equal(w.line('Beef Mince').value, '500 g'); assert.equal(w.line('Eggs').value, '6'); assert.equal(w.tabs[0].count, '6'); assert.deepEqual(heads(w), ['Fresh produce', 'Meat & seafood', 'Dairy & eggs', 'Bakery', 'Household', 'Or bring something along']);
  // walking: another order than the usual one, a minute apart
  const walk = async (...names) => { for (const n of names) { p.clock += 60_000; w = await p.see(); w = await p.use(w.line(n).act); } }; await walk('Bananas', 'Bread', 'Milk'); assert.equal(heads(w).at(-1), 'In the trolley'); assert.equal(w.line('Bread').ticked, true); assert.equal(w.screen.foot[0].buttons[0].label, 'Done shopping · 3 of 6'); assert.equal((await list()).length, 6, 'nothing is bought before it is done'); w = await p.use(w.line('Bread').act); assert.equal(w.line('Bread').ticked, false); await walk('Bread');
  // the trolley is still there after the app was closed
  const again = new Phone(structuredClone(p.kept)); await again.do('start', { kept: again.kept }); assert.equal((await again.see()).line('Milk').ticked, true); await again.rest(); again.end();
  await walk('Eggs', 'Beef Mince', 'Dish Soap'); w = await p.use(w.screen.foot[0].buttons[0].act); assert.equal(w.screen.sheet.title, 'Shopping done'); assert.equal(w.screen.sheet.parts[0].text, '6 things are in your kitchen now.'); assert.match(w.screen.sheet.parts[1].text, /^Next time: Dairy & eggs comes before Meat & seafood\.$/); assert.deepEqual(await list(), []);
  // undone whole, and done again
  w = await p.use(w.screen.sheet.foot[0].buttons[0].act); assert.equal((await list()).length, 6); assert.equal(w.line('Milk').ticked, false); for (const n of ['Milk', 'Bananas', 'Bread', 'Eggs', 'Beef Mince', 'Dish Soap']) await walk(n); w = await p.act('finish'); await p.act('close'); w = await p.type('milk'); assert.equal(w.line('Milk').note, 'got it'); assert.equal(await why(p, 'milk'), 'bought today'); p.clock += 3 * DAY; w = await p.see(); assert.equal(w.line('Milk').note, 'probably have'); assert.equal(w.line('Milk').guess, true); assert.equal(await why(p, 'milk'), 'Probably still there: bought 3 days ago'); assert.equal((await item('milk')).qty, 1, 'the web knows it too'); p.end();
});

test('what somebody says stands, and amounts are there only for who wants them', async () => {
  const p = await phone(); let w = await p.type('milk'); w = await p.use(w.line('Milk').keys[0].act); assert.equal(field(w, 'much').text, ''); w = await p.use(w.screen.sheet.parts.find((x) => x.part === 'choices').act, 'out'); assert.equal(w.line('Milk').note, 'out'); assert.equal((await item('milk')).qty, 0); await p.act('close'); assert.equal(await why(p, 'milk'), 'you said so today'); p.clock += 40 * DAY; w = await p.see(); assert.equal(w.line('Milk').mark, 'bad'); assert.equal(w.line('Milk').guess, undefined); p.clock -= 40 * DAY;
  const eggs = (await item('eggs')).id; w = await p.type('eggs'); await p.act('thing', eggs); w = await p.act('saveThing', eggs, undefined, { much: 'some' }); assert.match(w.screen.sheet.parts[0].text, /as a number/); w = await p.act('saveThing', eggs, undefined, { much: '4' }); assert.match(w.line('Eggs').note, /· 4$/); await p.act('thing', eggs); w = await p.act('saveThing', eggs, undefined, { much: '' }); assert.doesNotMatch(w.line('Eggs').note, /·/); assert.equal((await item('eggs')).counted, false);
  w = await p.act('tab', undefined, 'shop'); assert.equal(w.screen.sections[0].title, 'Probably need soon'); assert.equal(w.parts[0].buttons[0].label, 'Milk'); w = await p.use(w.parts[0].buttons[0].act); await p.act('line', w.line('Milk').keys[0].act.of); w = await p.act('saveLine', w.line('Milk').keys[0].act.of, undefined, { much: '2 l' }); assert.equal(w.line('Milk').value, '2 litres'); assert.deepEqual((await list()).map((e) => [e.qty, e.unit]), [[2, 'l']]);
  w = await p.act('already', w.line('Milk').keys[0].act.of); assert.deepEqual(await list(), []); w = await p.type('milk'); assert.equal(w.line('Milk').mark, 'good'); w = await p.type('dish'); assert.deepEqual(w.parts.filter((x) => x.act.act !== 'new').map((x) => x.title), ['Dish Soap']); p.end();
});

test('typing finds, keeps the amount, and can be undone', async () => {
  await s.sam('POST', '/api/items', { name: 'chicken breast', unit: 'g' }); await s.sam('POST', '/api/items', { name: 'chives' }); const p = await phone(); let w = await p.type('750 ch'); assert.equal(w.parts[0].title, 'Chicken Breast'); assert.equal(w.parts[0].value, '750 g'); w = await p.act('enter'); assert.equal(w.line('Chicken Breast').value, '750 g'); assert.equal(w.screen.find.text, '');
  p.heard(); w = await p.act('removeLine', w.line('Chicken Breast').keys[0].act.of); assert.equal(w.line('Chicken Breast'), undefined); w = await p.use(p.said.splice(0)[0].undo); assert.equal(w.line('Chicken Breast').value, '750 g'); w = await p.type('zucchini'); assert.equal(w.parts.at(-1).act.act, 'new'); w = await p.act('enter'); assert.ok(w.line('Zucchini')); w = await p.use(p.said.splice(0).at(-1).undo); assert.equal(w.line('Zucchini'), undefined); await clear(); p.end();
});

test('a recipe: what is needed and what is probably there, cooking, and its guesses undone', async () => {
  const p = await phone(); await p.act('tab', undefined, 'cook'); let w = await p.act('write'); w = await p.act('saveRecipe', undefined, undefined, { title: '' }); assert.equal(w.parts[0].text, 'A recipe needs a title.');
  await s.sam('POST', '/api/items', { name: 'plain flour', qty: 100, unit: 'g' }); await s.sam('POST', '/api/items', { name: 'fresh cream' }); await p.do('wake'); await p.rest(); await p.act('state', (await item('fresh cream')).id, 'have');
  w = await p.act('saveRecipe', undefined, undefined, { title: 'Pancakes', servings: '4', prep: '5', cook: '15', tags: 'Breakfast', ingredients: '# Batter\n250 g plain flour\n2 eggs\n300 ml oat drink\n100 ml fresh cream', steps: '1. Whisk 250 g plain flour and the oat drink.\n2. Fry for 2-3 minutes.', notes: '' }); const id = Number(w.key.split(' ')[1]); assert.match(w.key, /^recipe \d+$/); assert.equal(w.line('oat drink').value, 'need'); assert.equal(w.line('eggs').value, 'got it');
  w = await p.use(w.parts.find((x) => x.part === 'number').amount.set, '8'); w = await p.use(w.screen.foot[0].buttons[0].act); const sheet = () => w.screen.sheet.parts.filter((x) => x.part === 'line').map((x) => [x.title, x.keys[0].icon === 'arrowDown', x.value]); assert.deepEqual(sheet(), [['Plain Flour', true, '400 g'], ['Oat Drink', true, '600 ml'], ['Eggs', false, '4'], ['Fresh Cream', false, '200 ml']]); assert.match(w.screen.sheet.parts.find((x) => x.title === 'Plain Flour').note, /you have 100 g/);
  w = await p.use(w.screen.sheet.parts.find((x) => x.title === 'Eggs').act); assert.equal(sheet().filter((x) => x[1]).length, 3); w = await p.use(w.screen.sheet.parts.find((x) => x.title === 'Oat Drink').act); assert.equal(w.screen.sheet.foot[0].buttons[0].label, 'Add 2 to the list'); p.heard(); w = await p.act('addFor'); const said = p.said.splice(0); assert.equal(said[0].text, '2 on the list'); assert.deepEqual((await list()).map((e) => [e.name.toLowerCase(), e.qty, e.unit, e.recipeId]).sort(), [['eggs', 4, null, id], ['plain flour', 400, 'g', id]].sort()); w = await p.act('tab', undefined, 'shop'); assert.equal(w.line('Eggs').note, 'Pancakes'); assert.equal(await why(p, 'oat drink'), 'you said so today', 'moving a line across is saying so'); await p.use(said[0].undo); assert.deepEqual(await list(), []);
  // a timer, and the cooking view
  await p.act('tab', undefined, 'cook'); w = await p.act('recipe', id); await p.act('servings', [id], '1'); w = await p.act('cook', id); assert.equal(w.screen.full, true); w = await p.act('turn', 1); const steps = w.parts.filter((x) => x.part === 'step'); assert.equal(steps.length, 1, 'one step at a time'); const span = steps[0].spans.find((x) => x.act); w = await p.use(span.act); assert.equal(w.running[0].value, '2:30'); p.clock += 151_000; await p.do('tick'); assert.ok(p.other.some((d) => d.do === 'ring' && d.text === 'Timer done: 2½ min · Pancakes')); w = await p.see(); w = await p.act('stop', w.running[0].keys.at(-1).act.of);
  // done: nothing is asked. What a person said stays, what is counted goes down, the rest is a guess
  assert.equal(w.screen.foot[2].buttons[0].label, 'Done'); p.heard(); w = await p.use(w.screen.foot[2].buttons[0].act); assert.equal(w.key, `recipe ${id}`); const told = p.said.splice(0)[0]; assert.match(told.text, /Eggs: probably low/); assert.match(told.text, /Plain Flour: 38 g left|Plain Flour: 37½ g left/); assert.doesNotMatch(told.text, /Cream/); assert.equal((await item('plain flour')).qty, 37.5); await p.act('tab', undefined, 'shop'); w = await p.type('fresh cream'); assert.equal(w.line('Fresh Cream').mark, 'good'); assert.match(await why(p, 'fresh cream'), /you said so today/); assert.equal(await why(p, 'eggs'), 'Probably running low: used for Pancakes'); w = await p.type('eggs');
  await p.use(told.undo); w = await p.see(); assert.equal((await item('plain flour')).qty, 100); assert.equal(w.line('Eggs').mark, 'good');
  // an edit keeps the links
  await p.act('tab', undefined, 'cook'); await p.act('recipe', id); w = await p.act('write', id); const text = w.parts.find((x) => x.field?.id === 'ingredients').field.text; w = await p.act('saveRecipe', undefined, undefined, { ingredients: text.replace('2 eggs', '3 eggs') }); const r = await s.sam('GET', `/api/recipes/${id}`); assert.equal(r.ingredients[1].quantity, 3); assert.ok(r.ingredients.every((i) => i.itemId)); await p.act('deleteRecipe', id); p.end();
});

test('a shop without a connection is kept and sent later, once', async () => {
  await clear(); for (const n of ['Bananas', 'Bread']) await s.sam('POST', '/api/list', { name: n, qty: null }); const p = await phone(); let w = await p.see(); await s.down(); w = await p.use(w.line('Bananas').act); w = await p.use(w.line('Bread').act); w = await p.act('finish'); assert.match(w.screen.sheet.parts[1].text, /no connection/); await p.act('close'); w = await p.see(); assert.equal(w.line('Bread'), undefined);
  const q = new Phone(structuredClone(p.kept)); await q.do('start', { kept: q.kept }); await q.rest(); assert.equal((await q.see()).line('Bread'), undefined, 'also after a restart'); await s.up(); assert.equal((await list()).length, 2); await q.do('wake'); await q.rest(); assert.deepEqual(await list(), []); assert.deepEqual(q.kept.unsent, []); const n = (await s.sam('GET', '/api/kitchen')).trips.length; await p.do('wake'); await p.rest(); assert.equal((await s.sam('GET', '/api/kitchen')).trips.length, n, 'the same shop twice is one shop'); p.end(); q.end();
});

test('importing pasted text, with its lines matched to the pantry', async () => {
  const p = await phone(); await s.sam('POST', '/api/items', { name: 'Fettuccine pasta', unit: 'g' }); await s.sam('POST', '/api/items', { name: 'Parmesan', unit: 'g' }); await p.do('wake'); await p.rest();
  await p.do('link', { text: 'Creamy pasta 🍝\nIngredients:\n500 g pasta\n1 cup grated parmesan\n2 zebra carrots\nMethod:\nBoil the pasta for 10 minutes\nServe with parmesan' }); await p.rest(); let w = await p.see(); assert.equal(w.screen.title, 'Import a recipe'); const pick = (l) => w.parts.find((x) => x.part === 'pick' && x.label === l); assert.equal(pick('1 cup grated parmesan').on, String((await s.sam('GET', '/api/items')).find((i) => i.name === 'Parmesan').id));
  assert.equal(pick('500 g pasta').options[0].label, 'Fettuccine Pasta (more specific)'); w = await p.use(pick('500 g pasta').act, 'new'); assert.equal(pick('500 g pasta').on, 'new'); w = await p.act('saveRecipe', undefined, undefined, { title: 'Creamy pasta' }); assert.match(w.key, /^recipe/); const items = await s.sam('GET', '/api/items'); assert.deepEqual(['Pasta', 'Zebra Carrots'].map((n) => items.filter((i) => i.name === n).length), [1, 1]);
  await p.do('link', { text: 'Look at this http://127.0.0.1:9/recipe' }); await p.rest(); w = await p.see(); assert.equal(w.screen.title, 'Import a recipe'); assert.equal(w.parts[0].tone, 'bad', 'the reason is there'); assert.ok(w.parts.some((x) => x.field?.id === 'url')); p.end();
});

test('recipes are found by an ingredient nobody opened on this phone', async () => {
  await s.sam('POST', '/api/recipes', { title: 'Winter soup', ingredients: [{ raw: '1 swede & leek', name: 'swede & leek' }], steps: [] }); const p = await phone(); await p.act('tab', undefined, 'cook'); const tiles = (w) => w.parts.filter((x) => x.part === 'tile').map((x) => x.title);
  assert.deepEqual(tiles(await p.type('swede & l')), ['Winter soup']); assert.deepEqual(tiles(await p.type('no such thing')), []); assert.ok(tiles(await p.type('')).length > 1); p.end();
});

test('two phones, a lost connection and a restart', async () => {
  const p = await phone(); await p.act('set', 'notify', true); await s.alex('POST', '/api/list', { name: 'Bananas' }); await s.alex('POST', '/api/list', { name: 'Bread rolls' }); await p.do('event', { topic: 'list', by: 'Alex', seen: false }); await p.rest(); assert.equal(p.other.find((d) => d.do === 'notify').text, 'Alex added Bananas and Bread Rolls');
  let w = await p.act('tab', undefined, 'shop'); assert.ok(w.line('Bananas')); await s.down();
  p.heard(); const id = w.line('Bananas').keys[0].act.of; await p.do('act', { act: 'removeLine', of: id }); assert.equal((await p.see()).line('Bananas'), undefined, 'at once'); await p.rest(); w = await p.see(); assert.ok(w.line('Bananas'), 'and back, because it was not saved'); assert.match(p.heard()[0], /could not be reached/); assert.match(w.parts[0].text, /This is what was here last/);
  const again = new Phone(structuredClone(p.kept)); await again.do('start', { kept: again.kept }); assert.ok((await again.see()).line('Bananas'), 'there before any answer'); await again.rest(); await s.up(); await again.do('event', { topic: 'open' }); await again.rest(); w = await again.see(); assert.ok(w.line('Bananas')); assert.ok(!w.parts.some((x) => x.tone === 'warn'));
  w = await again.act('disconnect'); assert.equal(w.key, 'connect'); assert.deepEqual(Object.keys(again.kept).sort(), ['look', 'settings']); p.end(); again.end();
});

test('away from home: nothing of it reaches home', async () => {
  await clear(); for (const name of ['Milk', 'Bread']) await s.sam('POST', '/api/list', { name, qty: null }); const p = await phone(); let w = await p.act('tab', undefined, 'shop'); const home = async () => JSON.stringify([await list(), await s.sam('GET', '/api/kitchen'), await s.sam('GET', '/api/items'), await s.sam('GET', '/api/stores')]); const before = await home();
  const menu = (x) => x.screen.byTitle?.[0] ?? x.screen.by_title[0]; w = await p.use(menu(w).menu.find((x) => x.label === 'Away from home').act); assert.equal(w.screen.sheet.title, 'Away from home'); w = await p.act('leaveWho', undefined, 'no'); w = await p.act('leaveDays', undefined, '7'); w = await p.act('leave'); assert.ok(w.screen.sections.some((x) => x.title === 'Away from home')); assert.equal(w.line('Milk'), undefined, 'a list of its own'); assert.equal(w.tabs[0].count ?? '', '');
  await p.type('2 l milk'); w = await p.act('enter'); await p.type('sunscreen'); w = await p.act('enter'); assert.equal(w.line('Milk').value, '2 litres'); assert.ok(heads(w).includes('Dairy & eggs')); assert.equal(w.tabs[0].count, '2'); assert.deepEqual(p.heard().slice(-2), ['Milk is on your away list', 'Sunscreen is on your away list']);
  w = await p.use(w.line('Milk').act); w = await p.use(w.line('Sunscreen').act); assert.ok(heads(w).includes('Bought here'));
  const r = await s.sam('POST', '/api/recipes', { title: 'Away stew', servings: 2, ingredients: [{ raw: '500 g beef mince', quantity: 500, quantityMax: null, unit: 'g', name: 'beef mince', note: null, section: null }], steps: ['Cook.'] }); const then = await home(); await p.do('wake'); await p.rest(); await p.act('recipe', r.id); await p.act('toList', r.id); w = await p.see(); assert.match(w.screen.sheet.foot[0].buttons[0].label, /to your away list/); await p.act('addFor'); await p.act('cooked', r.id); assert.match(p.heard().at(-1), /stays as it is/);
  assert.equal(await home(), then, 'the server heard nothing'); assert.deepEqual(JSON.parse(then)[0], JSON.parse(before)[0]);
  // a restart, and a week later it asks but does not end by itself
  const kept = JSON.parse(JSON.stringify(p.kept)); const q = new Phone(structuredClone(kept)); await q.do('start', { kept }); await q.rest(); await q.act('tab', undefined, 'shop'); w = await q.see(); assert.ok(w.line('Sunscreen')); q.clock += 8 * DAY; w = await q.see(); assert.ok(w.screen.sections.some((x) => x.title === 'Are you home again?')); w = await q.act('stillAway'); assert.ok(w.screen.sections.some((x) => x.title === 'Away from home')); q.end();
  // home: nothing comes along unless it is ticked, also something nobody at home has heard of
  await p.act('tab', undefined, 'shop'); w = await p.act('imHome'); assert.ok(w.screen.sheet.parts.filter((x) => x.part === 'line').every((x) => !x.ticked)); assert.equal(w.screen.sheet.foot[1].buttons[0].label, 'Nothing came home'); await p.act('home'); assert.equal(p.heard().at(-1), 'Welcome home'); assert.equal(await home(), then); w = await p.see(); assert.ok(w.line('Bread'), 'the list at home is back');
  await p.act('awayAgain', kept.away.stay); w = await p.act('imHome'); await p.use(w.screen.sheet.parts.find((x) => x.title === 'Sunscreen').act); w = await p.see(); assert.equal(w.screen.sheet.foot[1].buttons[0].label, 'Put 1 in the kitchen'); await p.act('home'); await p.rest(); const sun = await item('sunscreen'); assert.ok(sun); const f = (await s.sam('GET', '/api/kitchen')).items.find((x) => x.itemId === sun.id); assert.equal(f.said.state, 'have'); assert.deepEqual(f.bought, [], 'it is no shop: no rhythm comes of it'); assert.equal((await s.sam('GET', '/api/kitchen')).trips.length, JSON.parse(then)[1].trips.length); assert.equal((await list()).length, 2); await clear(); p.end();
});

test('the maps: the kitchen as it was built, and a shop that draws itself', async () => {
  await clear(); const blocks = [{ id: 'fridge01', kind: 'block', x: 1, y: 1, w: 2, d: 3, h: 6, rot: 90, label: 'Fridge', color: '#8fb8de' }, { id: 'ontop001', kind: 'block', x: 1, y: 1, w: 1, d: 1, h: 1, rot: 0, label: 'Basket', color: '#e8c170' }, { id: 'wall0001', kind: 'wall', x: 0, y: 0, w: 9, d: 1, h: 8, rot: 0, label: '', color: '#a4a4a4' }]; const built = await s.sam('PUT', '/api/layouts/pantry', { blocks });
  const p = await phone(); let w = await p.see(); const eggs = (await item('eggs')).id; await p.act('thing', eggs); w = await p.act('keepIn', eggs, 'Fridge'); await p.act('close'); w = await p.act('kitchen'); assert.equal(w.screen.title, 'My kitchen'); const map = () => w.parts.find((x) => x.part === 'map').boxes; assert.deepEqual(map().map((b) => b.label ?? ''), ['', 'Fridge', 'Basket'], 'the wall behind, the basket on the fridge'); assert.equal(map()[2].z, 6); assert.deepEqual([map()[1].w, map()[1].d, map()[1].colour], [3, 2, '#8fb8de']); assert.equal(w.screen.sections.find((x) => x.id === 'place').title, 'Fridge'); assert.ok(w.screen.sections.find((x) => x.id === 'place').parts.some((x) => x.title === 'Eggs'));
  w = await p.act('turnKitchen'); assert.deepEqual([map().find((b) => b.label === 'Fridge').w, map().find((b) => b.label === 'Fridge').d], [2, 3]); assert.deepEqual(await s.sam('GET', '/api/layouts/pantry'), built, 'looking changes nothing'); await p.do('back'); assert.ok(!(await p.see()).parts.some((x) => x.part === 'map'));
  for (const name of ['Bananas', 'Bread', 'Milk']) await s.sam('POST', '/api/list', { name, qty: null }); const shop = await s.sam('POST', '/api/stores', { name: 'Map shop' }); await p.do('wake'); await p.rest(); await p.act('tab', undefined, 'shop'); await p.act('store', shop.id); w = await p.act('shopMap'); assert.equal(map().find((b) => b.label === 'Bakery').note, '1 to get'); assert.equal(map().length, 9); w = await p.act('part', 'Bakery'); assert.ok(w.line('Bread')); assert.equal(w.line('Milk'), undefined);
  await p.act('trade'); p.heard(); w = await p.act('part', 'Dairy & eggs'); assert.equal(p.said.at(-1).text, 'Bakery and Dairy & eggs traded places'); const order = async () => (await s.sam('GET', '/api/stores')).find((x) => x.id === shop.id).order; assert.ok((await order()).indexOf('Bread') < (await order()).indexOf('Milk & cream')); w = await p.act('shopMap'); assert.deepEqual(heads(w), ['Fresh produce', 'Bakery', 'Dairy & eggs']); await clear(); p.end();
});

test('a list from another app is shown first, and saved when the person says so', async () => {
  await clear(); const p = await phone(); await p.act('settings'); await p.act('page', undefined, 'items'); let w = await p.act('bringFile'); const d = p.other.find((x) => x.do === 'file'); assert.ok(d, 'the phone is asked for a file');
  const r = await fetch(d.url, { method: 'POST', headers: d.headers, body: readFileSync(new URL('../../packages/server/test/fixtures/list.pdf', import.meta.url)) }); await p.do('answer', { id: d.id, status: r.status, body: await r.text() }); await p.rest(); w = await p.see();
  assert.equal(w.screen.sheet.title, 'Add this list?'); assert.ok(w.screen.sheet.parts.some((x) => x.text === 'For the list: 27')); assert.ok(w.screen.sheet.parts.some((x) => x.text === 'Crossed off: 26')); assert.deepEqual(await list(), [], 'nothing yet');
  p.heard(); w = await p.act('bring'); assert.deepEqual(p.heard(), ['27 on the list, the rest found by typing']); assert.equal((await list()).length, 27); assert.ok(await item('clangle')); await clear(); p.end();
});

test('stores, duplicates, another device', async () => {
  const p = await phone(); await p.act('settings'); await p.act('page', undefined, 'stores'); let w = await p.act('newShop', undefined, undefined, { shop: 'Corner shop' }); w = await p.use(w.line('Corner shop').act); const areas = () => w.screen.sheet.parts.filter((x) => x.part === 'line').map((x) => x.title); assert.equal(areas()[0], 'Fresh produce'); assert.match(w.screen.sheet.parts[0].text, /most shops have/); w = await p.use(w.screen.sheet.parts.find((x) => x.title === 'Meat & seafood').keys[0].act); assert.equal(areas()[0], 'Meat & seafood'); assert.match(w.screen.sheet.parts[0].text, /order you made/); const shop = (await s.sam('GET', '/api/stores')).find((x) => x.name === 'Corner shop'); assert.equal(shop.order[0], 'Beef & lamb'); assert.ok(shop.orderAt);
  await p.act('close'); await s.sam('POST', '/api/list', { name: 'Apples' }); await s.sam('POST', '/api/list', { name: 'Lamb chops' }); await p.do('wake'); await p.rest(); w = await p.act('tab', undefined, 'shop'); assert.equal(w.screen.by_title[0].word, 'Corner shop'); assert.equal(heads(w)[0], 'Meat & seafood');
  await s.sam('POST', '/api/items', { name: 'Yoghurt', qty: 2 }); await s.sam('POST', '/api/items', { name: 'Yogurt', qty: 1 }); await p.act('settings'); w = await p.act('page', undefined, 'duplicates'); const card = w.screen.sections.find((x) => x.parts.some((y) => y.title === 'Yogurt')); assert.equal(card.title, 'Almost the same spelling'); const keep = card.parts.at(-1).buttons.find((b) => b.label === 'Keep Yoghurt'); assert.ok(keep.act.ask); await p.use(keep.act); const y = (await s.sam('GET', '/api/items')).filter((i) => /yog/i.test(i.name)); assert.deepEqual(y.map((i) => [i.name, i.qty, i.aliases]), [['Yoghurt', 3, ['Yogurt']]]);
  w = await p.act('page', undefined, 'server'); await p.act('pairing'); w = await p.act('makeCode', undefined, undefined, { device: 'Tablet', address: s.url }); const code = w.screen.sheet.parts[0].text; assert.match(code, /^TP1-/); await p.act('close'); const q = new Phone(); await q.do('start', { kept: {} }); await q.do('link', { text: `${s.url}/?pair=${encodeURIComponent(code)}` }); w = await q.act('connect'); assert.equal(w.screen.join.step, 'done'); w = await q.act('entered'); assert.equal(w.key, 'shop'); w = await p.act('page', undefined, 'server'); const tablet = w.line('Tablet'); assert.match(tablet.note, /^Last used \d+ [A-Z][a-z]{2} 20\d\d$/); await p.use(tablet.keys[0].act); await q.do('wake'); await q.rest(); w = await q.see(); assert.match(w.parts[0].text, /does not know this device/); p.end(); q.end();
});

// ---------- by voice, as TurboSuite asks it ----------
let asked = 0;
/** Asks and gives the one answer there may be; `late`: the host gives up waiting. */
async function voice(p, command, words = '', { late = false } = {}) {
  const to = ++asked; const mine = () => p.other.filter((d) => d.do === 'speak' && d.to === to); await Promise.all([p.do('voice', { to, command, captures: { item: words, dish: words } }), late && p.do('late', { to })]);
  for (let i = 0; i < 200 && !mine().length; i++) await new Promise((r) => setTimeout(r, 10)); await p.rest(); assert.equal(mine().length, 1, `${command} ${words}: one answer, not ${JSON.stringify(mine())}`); return mine()[0];
}
test('voice: adding and taking off, said only when the server has it', async () => {
  const p = await phone(); for (const e of await s.sam('GET', '/api/list')) await s.sam('DELETE', `/api/list/${e.id}`); await s.sam('POST', '/api/items', { name: 'five spice' }); await s.sam('POST', '/api/items', { name: 'Chicken thighs' });
  const list = async () => (await s.sam('GET', '/api/list')).map((e) => [e.name.toLowerCase(), e.qty, e.unit]); const say = async (c, w, o) => { const a = await voice(p, c, w, o); return `${a.ok ? 'yes' : a.final ? 'NO' : 'no'}: ${a.speech}`; };
  assert.equal(await say('add_item', 'some milk please'), 'yes: Added Milk to the list.'); assert.equal(await say('add_item', 'milk'), 'yes: Milk is already on the list.'); assert.equal(await say('add_item', 'two litres of milk'), 'yes: Added 2 litres of Milk to the list.'); assert.deepEqual(await list(), [['milk', 2, 'l']]);
  assert.equal(await say('add_item', 'eggs and bread'), 'yes: Added Eggs and Bread to the list.'); assert.equal(await say('add_item', 'five spice'), 'yes: Added Five Spice to the list.'); assert.equal(await say('add_item', 'half a kilo of mince'), 'yes: Added 500 g of Mince to the list.'); assert.equal(await say('add_item', 'wibble and wobble'), 'yes: Added Wibble and Wobble to the list.');
  let l = await list(); for (const [n, q, u] of [['mince', 0.5, 'kg'], ['five spice', null], ['wibble and wobble', null]]) { const e = l.find((x) => x[0] === n); assert.ok(e, `${n} in ${JSON.stringify(l)}`); assert.equal(e[1], q); if (u) assert.equal(e[2], u); }
  assert.equal(await say('add_item', 'chicken'), 'yes: Added Chicken to the list.', 'never a near match'); assert.equal((await list()).some((x) => x[0] === 'chicken thighs'), false); assert.equal(await say('add_item', ''), 'no: What should I add?');
  // somebody else put something there that this phone has not heard of
  await s.alex('POST', '/api/list', { name: 'Birthday candles', qty: null }); await s.alex('POST', '/api/list', { name: 'Chicken thighs', qty: null }); assert.equal(await say('remove_item', 'the birthday candles'), 'yes: Birthday Candles is off the list.'); assert.equal(await say('remove_item', 'chicken'), 'yes: Chicken is off the list.', 'the same words win');
  await s.alex('POST', '/api/list', { name: 'Chicken stock', qty: null }); assert.match(await say('remove_item', 'chicken'), /^no: .*Which one, Chicken Thighs or Chicken Stock\?$/); assert.equal((await list()).filter((x) => /chicken/.test(x[0])).length, 2); assert.equal(await say('remove_item', 'caviar'), 'no: Caviar is not on the list.');
  p.end();
});
test('voice: what is on the list, in the house, and to cook', async () => {
  const p = await phone(); for (const e of await s.sam('GET', '/api/list')) await s.sam('DELETE', `/api/list/${e.id}`); const say = async (c, w) => (await voice(p, c, w)).speech;
  assert.equal(await say('read_list'), 'There is nothing on the list.'); await s.sam('POST', '/api/list/many', { lines: [{ name: 'Bin bags' }, { name: 'Bananas' }, { name: 'Flour', qty: 750, unit: 'g' }] }); assert.match(await say('read_list'), /^3 things on the list: Bananas, 750 g of Flour and Bin Bags\.$/);
  const id = async (n) => (await s.sam('GET', '/api/items')).find((i) => i.name.toLowerCase() === n).id; const states = async (n, state, person) => s.sam('PUT', '/api/kitchen/states', { states: [{ itemId: await id(n), state, person, why: person ? '' : 'Pancakes' }], changes: [] });
  for (const n of ['saffron', 'smoked paprika', 'almond milkshake', 'capers', 'tofu']) await s.sam('POST', '/api/items', { name: n }); await states('saffron', 'have', true); await states('almond milkshake', 'low', false); await states('capers', 'out', true); await states('tofu', 'out', false);
  assert.equal(await say('have_item', 'any saffron left'), 'You have Saffron. You said so today.'); assert.equal(await say('have_item', 'almond milkshake in the fridge'), 'You are probably running low on Almond Milkshake. Used for Pancakes.'); assert.equal(await say('have_item', 'smoked paprika'), 'As far as I know you have not bought Smoked Paprika yet.'); assert.equal(await say('have_item', 'plutonium'), 'TurboPantry has never heard of Plutonium.');
  const soon = await say('read_soon'); assert.match(soon, /You are out of [^.]*Capers/); assert.match(soon, /Probably out: [^.]*Tofu/); assert.match(soon, /Probably low: [^.]*Almond Milkshake/);
  // a recipe this phone never opened, found by what is in it: only the server knows
  await s.sam('POST', '/api/recipes', { title: 'Green soup', ingredients: [{ raw: 'a leek', quantity: 1, quantityMax: null, unit: null, name: 'zucchini flowers', note: null, section: null }], steps: ['Boil.'] }); assert.equal(await say('find_recipe', 'zucchini flowers'), 'You have one: Green soup.'); assert.equal(await say('find_recipe', 'green soup'), 'You have one: Green soup.'); assert.equal(await say('find_recipe', 'moon cheese'), 'I found no recipe for moon cheese.');
  p.end();
});
test('voice: no server, no answer in time, away from home, not connected', async () => {
  const p = await phone(); await s.sam('POST', '/api/list', { name: 'Bananas', qty: null }); await voice(p, 'read_list'); const kept = structuredClone(p.kept); const before = JSON.stringify(await s.sam('GET', '/api/list')); p.end();
  await s.down(); const q = new Phone(structuredClone(kept)); await q.do('start', { kept }); let a = await voice(q, 'read_list'); assert.match(a.speech, /Bananas.*could not be reached.*what was here last/); assert.equal(a.ok, true); for (const c of ['add_item', 'remove_item']) { a = await voice(q, c, 'bananas'); assert.equal(a.ok, false); assert.equal(a.final, true); assert.match(a.speech, /could not be reached. Nothing was changed.$/); } a = await voice(q, 'have_item', 'saffron'); assert.match(a.speech, /^You have Saffron.*what was here last/);
  // away: that list is on this phone alone and needs no server
  await q.act('leaving'); await q.act('leaveWho', undefined, 'no'); await q.act('leave'); a = await voice(q, 'add_item', 'sunscreen'); assert.equal(a.speech, 'Added Sunscreen to your away list.'); assert.equal((await voice(q, 'read_list')).speech, '1 thing on your away list: Sunscreen.'); assert.equal((await voice(q, 'remove_item', 'sunscreen')).speech, 'Sunscreen is off your away list.'); assert.match((await voice(q, 'have_item', 'saffron')).speech, /^At home: You have Saffron/); q.end();
  await s.up(); assert.equal(JSON.stringify(await s.sam('GET', '/api/list')), before);
  // given up before the list came: nothing may happen afterwards
  const r = new Phone(structuredClone(kept)); await r.do('start', { kept }); a = await voice(r, 'add_item', 'dragonfruit', { late: true }); assert.equal(a.final, true); assert.match(a.speech, /Nothing was changed/); await r.rest(); assert.equal(JSON.stringify(await s.sam('GET', '/api/list')), before); r.end();
  const n = new Phone(); await n.do('start', { kept: {} }); a = await voice(n, 'add_item', 'milk'); assert.equal(a.final, true); assert.match(a.speech, /connect it/); assert.equal((await voice(n, 'late_nonsense')).ok, false); n.end();
});
test('voice: saying something ran out puts it on the list and marks it in the kitchen', async () => {
  const p = await phone(); for (const e of await s.sam('GET', '/api/list')) await s.sam('DELETE', `/api/list/${e.id}`); await s.sam('POST', '/api/items', { name: 'custard powder' }); await s.sam('POST', '/api/items', { name: 'golden syrup' }); const say = async (c, w) => (await voice(p, c, w)).speech;
  assert.equal(await say('out_item', 'custard powder'), 'Added Custard Powder to the list. Noted that you are out of Custard Powder.'); assert.equal(await say('have_item', 'custard powder'), 'You are out of Custard Powder. You said so today. It is on the list.');
  assert.equal(await say('low_item', 'golden syrup'), 'Added Golden Syrup to the list. Noted that you are running low on Golden Syrup.'); assert.match(await say('have_item', 'golden syrup'), /^You are running low on Golden Syrup\. You said so today\./);
  assert.equal(await say('out_item', 'custard powder'), 'Custard Powder is already on the list. Noted that you are out of Custard Powder.');
  assert.equal(await say('out_item', 'unobtainium'), 'Added Unobtainium to the list.', 'nothing to mark for a thing never heard of');
  const names = (await s.sam('GET', '/api/list')).map((e) => e.name.toLowerCase()).sort(); assert.deepEqual(names, ['custard powder', 'golden syrup', 'unobtainium']); p.end();
});
