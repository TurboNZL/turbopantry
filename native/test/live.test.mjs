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
async function phone() { const p = new Phone(); await p.do('start', { kept: {} }); await p.act('pair', undefined, undefined, { code: pair(s.url, s.token) }); await p.act('connect'); p.heard(); return p; }

test('pairing: a wrong code, a wrong token, and the right one', async () => {
  const p = new Phone(); await p.do('start', { kept: {} }); let w = await p.see(); assert.equal(w.key, 'connect'); assert.deepEqual(w.tabs, []);
  w = await p.act('pair', undefined, undefined, { code: 'nonsense' }); assert.match(w.parts[0].text, /starts with TP1-/);
  w = await p.act('pair', undefined, undefined, { code: pair(s.url, 'wrong') }); assert.match(w.screen.sheet.parts[0].text, /127\.0\.0\.1/); w = await p.act('connect'); assert.equal(w.key, 'connect'); assert.match(w.parts[0].text, /does not know this sign-in/); assert.equal(p.kept.server, undefined);
  w = await p.act('signIn', undefined, undefined, { address: 'http://127.0.0.1:1', token: 'x' }); assert.match(w.parts[0].text, /Nothing answered at/);
  w = await p.act('signIn', undefined, undefined, { address: `${s.url}/`, token: s.token }); assert.equal(w.key, 'shop'); assert.equal(p.kept.server.url, s.url); assert.equal(p.kept.user, 'Sam'); assert.ok(p.other.some((d) => d.do === 'listen')); p.end();
});

test('what stands in the way of connecting is said', async () => {
  let mode; const seen = []; const fake = createServer((q, r) => { seen.push(q.url); const json = (c, b) => { r.writeHead(c, { 'content-type': 'application/json' }); r.end(JSON.stringify(b)); };
    if (mode === 'access') { r.writeHead(302, { location: 'https://team.cloudflareaccess.com/login' }); return r.end('<html>'); } if (mode === 'page') return r.end('<html>'); if (mode === 'other') return json(200, { ok: true, name: 'TurboKeep' });
    json(q.url === '/api/health' ? 200 : 401, q.url === '/api/health' ? { ok: true, name: 'TurboPantry', version: mode, features: mode === 'old' ? undefined : ['kitchen'] } : { error: 'Wrong or missing token' }); });
  await new Promise((r) => fake.listen(0, '127.0.0.1', r)); const url = `http://127.0.0.1:${fake.address().port}`;
  const first = async (m, access = {}) => { mode = m; seen.length = 0; const p = new Phone(); await p.do('start', { kept: {} }); const w = await p.act('signIn', undefined, undefined, { address: url, token: 'x', ...access }); assert.equal(w.key, 'connect'); return [w.parts[0].text, w]; };
  assert.match((await first('access'))[0], /no service token in it/); assert.match((await first('access', { accessId: 'a', accessSecret: 'b' }))[0], /refused the service token/); assert.match((await first('page'))[0], /not TurboPantry/); assert.match((await first('other'))[0], /not TurboPantry/);
  const [t, w] = await first('old'); assert.match(t, /older than this app/); assert.ok(w.parts.some((x) => x.part === 'buttons' && x.buttons[0].label === 'Copy the command')); assert.deepEqual(seen, ['/api/health']); assert.match((await first('v2026.12.6'))[0], /does not know this sign-in/); fake.close();
});

const DAY = 86_400_000; const item = async (n) => (await s.sam('GET', '/api/items')).find((i) => i.name.toLowerCase() === n.toLowerCase()); const list = () => s.sam('GET', '/api/list'); const clear = async () => { for (const e of await list()) await s.sam('DELETE', `/api/list/${e.id}`); };
const heads = (w) => w.screen.sections.filter((x) => x.set === 'lines').map((x) => x.title); const field = (w, id) => w.screen.sheet.parts.find((x) => x.field?.id === id).field;

test('a first start, and a whole shop from the list to the kitchen', async () => {
  const p = await phone(); let w = await p.see(); assert.deepEqual(w.tabs.map((t) => t.label), ['Shop', 'Cook', 'Kitchen']); assert.equal(w.screen.sections[0].title, 'Often on a list'); w = await p.use(w.parts[0].buttons[0].act); assert.deepEqual(p.heard(), ['Milk is on the list']); assert.ok(w.line('Milk')); assert.equal(w.line('Milk').value, undefined, 'no amount nobody asked for'); const often = w.screen.sections.find((x) => x.id === 'often'); assert.equal(often.parts[0].buttons[0].label, 'Bread', 'the other offers stay, without the milk');
  await p.act('paste'); w = await p.act('savePaste', undefined, undefined, { lines: '- 500 g beef mince\nBread\n\n6 eggs\n☐ Bananas\nDish soap' }); assert.deepEqual(p.heard(), ['5 on the list']); assert.equal(w.line('Beef Mince').value, '500 g'); assert.equal(w.line('Eggs').value, '6'); assert.equal(w.tabs[0].count, '6'); assert.deepEqual(heads(w), ['Fresh produce', 'Meat & seafood', 'Dairy & eggs', 'Bakery', 'Household', 'Or bring something along']);
  // walking: another order than the usual one, a minute apart
  const walk = async (...names) => { for (const n of names) { p.clock += 60_000; w = await p.see(); w = await p.use(w.line(n).act); } }; await walk('Bananas', 'Bread', 'Milk'); assert.equal(heads(w).at(-1), 'In the trolley'); assert.equal(w.line('Bread').ticked, true); assert.equal(w.screen.foot[0].label, 'Done shopping · 3 of 6'); assert.equal((await list()).length, 6, 'nothing is bought before it is done'); w = await p.use(w.line('Bread').act); assert.equal(w.line('Bread').ticked, false); await walk('Bread');
  // the trolley is still there after the app was closed
  const again = new Phone(structuredClone(p.kept)); await again.do('start', { kept: again.kept }); assert.equal((await again.see()).line('Milk').ticked, true); await again.rest(); again.end();
  await walk('Eggs', 'Beef Mince', 'Dish Soap'); w = await p.use(w.screen.foot[0].act); assert.equal(w.screen.sheet.title, 'Shopping done'); assert.equal(w.screen.sheet.parts[0].text, '6 things are in your kitchen now.'); assert.match(w.screen.sheet.parts[1].text, /^Next time: Dairy & eggs comes before Meat & seafood\.$/); assert.deepEqual(await list(), []);
  // undone whole, and done again
  w = await p.use(w.screen.sheet.foot[0].act); assert.equal((await list()).length, 6); assert.equal(w.line('Milk').ticked, false); for (const n of ['Milk', 'Bananas', 'Bread', 'Eggs', 'Beef Mince', 'Dish Soap']) await walk(n); w = await p.act('finish'); await p.act('close'); w = await p.act('tab', undefined, 'kitchen'); assert.deepEqual(heads(w), ['Got it']); assert.equal(w.line('Milk').note, 'bought today'); assert.equal(w.line('Milk').guess, undefined); p.clock += 3 * DAY; w = await p.see(); assert.equal(w.line('Milk').note, 'probably · bought 3 days ago'); assert.equal(w.line('Milk').guess, true); assert.equal((await item('milk')).qty, 1, 'the web knows it too'); p.end();
});

test('what somebody says stands, and amounts are there only for who wants them', async () => {
  const p = await phone(); let w = await p.act('tab', undefined, 'kitchen'); w = await p.use(w.line('Milk').act); assert.equal(field(w, 'much').text, ''); w = await p.use(w.screen.sheet.parts.find((x) => x.part === 'choices').act, 'out'); assert.equal(w.line('Milk').note, 'you said so today'); assert.equal((await item('milk')).qty, 0); await p.act('close'); p.clock += 40 * DAY; w = await p.see(); assert.equal(w.line('Milk').mark, 'bad'); assert.equal(w.line('Milk').guess, undefined); p.clock -= 40 * DAY;
  const eggs = (await item('eggs')).id; await p.act('thing', eggs); w = await p.act('saveThing', eggs, undefined, { much: 'some' }); assert.match(w.screen.sheet.parts[0].text, /as a number/); w = await p.act('saveThing', eggs, undefined, { much: '4' }); assert.equal(w.line('Eggs').value, '4'); assert.equal(w.line('Eggs').note, undefined); await p.act('thing', eggs); w = await p.act('saveThing', eggs, undefined, { much: '' }); assert.equal(w.line('Eggs').value, undefined); assert.equal((await item('eggs')).counted, false);
  w = await p.act('tab', undefined, 'shop'); assert.equal(w.screen.sections[0].title, 'Probably need soon'); assert.equal(w.parts[0].buttons[0].label, 'Milk'); w = await p.use(w.parts[0].buttons[0].act); await p.act('line', w.line('Milk').keys[0].act.of); w = await p.act('saveLine', w.line('Milk').keys[0].act.of, undefined, { much: '2 l' }); assert.equal(w.line('Milk').value, '2 litres'); assert.deepEqual((await list()).map((e) => [e.qty, e.unit]), [[2, 'l']]);
  w = await p.act('already', w.line('Milk').keys[0].act.of); assert.deepEqual(await list(), []); w = await p.act('tab', undefined, 'kitchen'); assert.equal(w.line('Milk').mark, 'good'); w = await p.type('dish'); assert.deepEqual(w.parts.map((x) => x.title), ['Dish Soap']); p.end();
});

test('typing finds, keeps the amount, and can be undone', async () => {
  await s.sam('POST', '/api/items', { name: 'chicken breast', unit: 'g' }); await s.sam('POST', '/api/items', { name: 'chives' }); const p = await phone(); let w = await p.type('750 ch'); assert.equal(w.parts[0].title, 'Chicken Breast'); assert.equal(w.parts[0].value, '750 g'); w = await p.act('enter'); assert.equal(w.line('Chicken Breast').value, '750 g'); assert.equal(w.screen.find.text, '');
  p.heard(); w = await p.act('removeLine', w.line('Chicken Breast').keys[0].act.of); assert.equal(w.line('Chicken Breast'), undefined); w = await p.use(p.said.splice(0)[0].undo); assert.equal(w.line('Chicken Breast').value, '750 g'); w = await p.type('zucchini'); assert.equal(w.parts.at(-1).act.act, 'new'); w = await p.act('enter'); assert.ok(w.line('Zucchini')); w = await p.use(p.said.splice(0).at(-1).undo); assert.equal(w.line('Zucchini'), undefined); await clear(); p.end();
});

test('a recipe: what is needed and what is probably there, cooking, and its guesses undone', async () => {
  const p = await phone(); await p.act('tab', undefined, 'cook'); let w = await p.act('write'); w = await p.act('saveRecipe', undefined, undefined, { title: '' }); assert.equal(w.parts[0].text, 'A recipe needs a title.');
  await s.sam('POST', '/api/items', { name: 'plain flour', qty: 100, unit: 'g' }); await s.sam('POST', '/api/items', { name: 'fresh cream' }); await p.do('wake'); await p.rest(); await p.act('state', (await item('fresh cream')).id, 'have');
  w = await p.act('saveRecipe', undefined, undefined, { title: 'Pancakes', servings: '4', prep: '5', cook: '15', tags: 'Breakfast', ingredients: '# Batter\n250 g plain flour\n2 eggs\n300 ml oat drink\n100 ml fresh cream', steps: '1. Whisk 250 g plain flour and the oat drink.\n2. Fry for 2-3 minutes.', notes: '' }); const id = Number(w.key.split(' ')[1]); assert.match(w.key, /^recipe \d+$/); assert.equal(w.line('oat drink').value, 'need'); assert.equal(w.line('eggs').value, 'got it');
  w = await p.use(w.parts.find((x) => x.part === 'number').amount.set, '8'); w = await p.use(w.screen.foot[0].act); const sheet = () => w.screen.sheet.parts.filter((x) => x.part === 'line').map((x) => [x.title, x.keys[0].icon === 'arrowDown', x.value]); assert.deepEqual(sheet(), [['Plain Flour', true, '400 g'], ['Oat Drink', true, '600 ml'], ['Eggs', false, '4'], ['Fresh Cream', false, '200 ml']]); assert.match(w.screen.sheet.parts.find((x) => x.title === 'Plain Flour').note, /you have 100 g/);
  w = await p.use(w.screen.sheet.parts.find((x) => x.title === 'Eggs').act); assert.equal(sheet().filter((x) => x[1]).length, 3); w = await p.use(w.screen.sheet.parts.find((x) => x.title === 'Oat Drink').act); assert.equal(w.screen.sheet.foot[0].label, 'Add 2 to the list'); p.heard(); w = await p.act('addFor'); const said = p.said.splice(0); assert.equal(said[0].text, '2 on the list'); assert.deepEqual((await list()).map((e) => [e.name.toLowerCase(), e.qty, e.unit, e.recipeId]).sort(), [['eggs', 4, null, id], ['plain flour', 400, 'g', id]].sort()); w = await p.act('tab', undefined, 'shop'); assert.equal(w.line('Eggs').note, 'Pancakes'); w = await p.act('tab', undefined, 'kitchen'); assert.equal(w.line('Oat Drink').note, 'you said so today', 'moving a line across is saying so'); await p.use(said[0].undo); assert.deepEqual(await list(), []);
  // a timer, and the cooking view
  await p.act('tab', undefined, 'cook'); w = await p.act('recipe', id); await p.act('servings', [id], '1'); w = await p.act('cook', id); assert.equal(w.screen.full, true); w = await p.act('turn', 1); const span = w.parts.filter((x) => x.part === 'step')[1].spans.find((x) => x.act); w = await p.use(span.act); assert.equal(w.running[0].value, '2:30'); p.clock += 151_000; await p.do('tick'); assert.ok(p.other.some((d) => d.do === 'ring' && d.text === 'Timer done: 2½ min · Pancakes')); w = await p.see(); w = await p.act('stop', w.running[0].keys.at(-1).act.of);
  // done: nothing is asked. What a person said stays, what is counted goes down, the rest is a guess
  assert.equal(w.screen.foot[2].label, 'Done'); p.heard(); w = await p.use(w.screen.foot[2].act); assert.equal(w.key, `recipe ${id}`); const told = p.said.splice(0)[0]; assert.match(told.text, /Eggs: probably low/); assert.match(told.text, /Plain Flour: 38 g left|Plain Flour: 37½ g left/); assert.doesNotMatch(told.text, /Cream/); assert.equal((await item('plain flour')).qty, 37.5); w = await p.act('tab', undefined, 'kitchen'); assert.equal(w.line('Fresh Cream').mark, 'good'); assert.match(w.line('Fresh Cream').note, /you said so today/); assert.equal(w.line('Eggs').note, 'probably · used for Pancakes');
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
  w = await again.act('disconnect'); assert.equal(w.key, 'connect'); assert.deepEqual(Object.keys(again.kept).sort(), ['settings']); p.end(); again.end();
});

test('away from home: nothing of it reaches home', async () => {
  await clear(); for (const name of ['Milk', 'Bread']) await s.sam('POST', '/api/list', { name, qty: null }); const p = await phone(); let w = await p.act('tab', undefined, 'shop'); const home = async () => JSON.stringify([await list(), await s.sam('GET', '/api/kitchen'), await s.sam('GET', '/api/items'), await s.sam('GET', '/api/stores')]); const before = await home();
  const menu = (x) => x.screen.byTitle?.[0] ?? x.screen.by_title[0]; w = await p.use(menu(w).menu.find((x) => x.label === 'Away from home').act); assert.equal(w.screen.sheet.title, 'Away from home'); w = await p.act('leaveWho', undefined, 'no'); w = await p.act('leaveDays', undefined, '7'); w = await p.act('leave'); assert.ok(w.screen.sections.some((x) => x.title === 'Away from home')); assert.equal(w.line('Milk'), undefined, 'a list of its own'); assert.equal(w.tabs[0].count ?? '', '');
  await p.type('2 l milk'); w = await p.act('enter'); await p.type('sunscreen'); w = await p.act('enter'); assert.equal(w.line('Milk').value, '2 litres'); assert.ok(heads(w).includes('Dairy & eggs')); assert.equal(w.tabs[0].count, '2'); assert.deepEqual(p.heard().slice(-2), ['Milk is on your away list', 'Sunscreen is on your away list']);
  w = await p.use(w.line('Milk').act); w = await p.use(w.line('Sunscreen').act); assert.ok(heads(w).includes('Bought here'));
  const r = await s.sam('POST', '/api/recipes', { title: 'Away stew', servings: 2, ingredients: [{ raw: '500 g beef mince', quantity: 500, quantityMax: null, unit: 'g', name: 'beef mince', note: null, section: null }], steps: ['Cook.'] }); const then = await home(); await p.do('wake'); await p.rest(); await p.act('recipe', r.id); await p.act('toList', r.id); w = await p.see(); assert.match(w.screen.sheet.foot[0].label, /to your away list/); await p.act('addFor'); await p.act('cooked', r.id); assert.match(p.heard().at(-1), /stays as it is/);
  assert.equal(await home(), then, 'the server heard nothing'); assert.deepEqual(JSON.parse(then)[0], JSON.parse(before)[0]);
  // a restart, and a week later it asks but does not end by itself
  const kept = JSON.parse(JSON.stringify(p.kept)); const q = new Phone(kept); await q.do('start', { kept }); await q.rest(); await q.act('tab', undefined, 'shop'); w = await q.see(); assert.ok(w.line('Sunscreen')); q.clock += 8 * DAY; w = await q.see(); assert.ok(w.screen.sections.some((x) => x.title === 'Are you home again?')); w = await q.act('stillAway'); assert.ok(w.screen.sections.some((x) => x.title === 'Away from home')); q.end();
  // home: nothing comes along unless it is ticked, also something nobody at home has heard of
  await p.act('tab', undefined, 'shop'); w = await p.act('imHome'); assert.ok(w.screen.sheet.parts.filter((x) => x.part === 'line').every((x) => !x.ticked)); assert.equal(w.screen.sheet.foot[1].label, 'Nothing came home'); await p.act('home'); assert.equal(p.heard().at(-1), 'Welcome home'); assert.equal(await home(), then); w = await p.see(); assert.ok(w.line('Bread'), 'the list at home is back');
  await p.act('awayAgain', kept.away.stay); w = await p.act('imHome'); await p.use(w.screen.sheet.parts.find((x) => x.title === 'Sunscreen').act); w = await p.see(); assert.equal(w.screen.sheet.foot[1].label, 'Put 1 in the kitchen'); await p.act('home'); await p.rest(); const sun = await item('sunscreen'); assert.ok(sun); const f = (await s.sam('GET', '/api/kitchen')).items.find((x) => x.itemId === sun.id); assert.equal(f.said.state, 'have'); assert.deepEqual(f.bought, [], 'it is no shop: no rhythm comes of it'); assert.equal((await s.sam('GET', '/api/kitchen')).trips.length, JSON.parse(then)[1].trips.length); assert.equal((await list()).length, 2); await clear(); p.end();
});

test('the maps: the kitchen as it was built, and a shop that draws itself', async () => {
  await clear(); const blocks = [{ id: 'fridge01', kind: 'block', x: 1, y: 1, w: 2, d: 3, h: 6, rot: 90, label: 'Fridge', color: '#8fb8de' }, { id: 'ontop001', kind: 'block', x: 1, y: 1, w: 1, d: 1, h: 1, rot: 0, label: 'Basket', color: '#e8c170' }, { id: 'wall0001', kind: 'wall', x: 0, y: 0, w: 9, d: 1, h: 8, rot: 0, label: '', color: '#a4a4a4' }]; const built = await s.sam('PUT', '/api/layouts/pantry', { blocks });
  const p = await phone(); let w = await p.act('tab', undefined, 'kitchen'); const eggs = (await item('eggs')).id; await p.act('thing', eggs); w = await p.act('keepIn', eggs, 'Fridge'); await p.act('close'); w = await p.act('kitchenMap'); const map = () => w.parts.find((x) => x.part === 'map').boxes; assert.deepEqual(map().map((b) => b.label ?? ''), ['', 'Fridge', 'Basket'], 'the wall behind, the basket on the fridge'); assert.equal(map()[2].z, 6); assert.deepEqual([map()[1].w, map()[1].d, map()[1].colour], [3, 2, '#8fb8de']); assert.equal(w.screen.sections.find((x) => x.id === 'place').title, 'Fridge'); assert.ok(w.screen.sections.find((x) => x.id === 'place').parts.some((x) => x.title === 'Eggs'));
  w = await p.act('turnKitchen'); assert.deepEqual([map().find((b) => b.label === 'Fridge').w, map().find((b) => b.label === 'Fridge').d], [2, 3]); assert.deepEqual(await s.sam('GET', '/api/layouts/pantry'), built, 'looking changes nothing'); await p.do('back'); assert.ok(!(await p.see()).parts.some((x) => x.part === 'map'));
  for (const name of ['Bananas', 'Bread', 'Milk']) await s.sam('POST', '/api/list', { name, qty: null }); const shop = await s.sam('POST', '/api/stores', { name: 'Map shop' }); await p.do('wake'); await p.rest(); await p.act('tab', undefined, 'shop'); await p.act('store', shop.id); w = await p.act('shopMap'); assert.equal(map().find((b) => b.label === 'Bakery').note, '1 to get'); assert.equal(map().length, 9); w = await p.act('part', 'Bakery'); assert.ok(w.line('Bread')); assert.equal(w.line('Milk'), undefined);
  await p.act('trade'); p.heard(); w = await p.act('part', 'Dairy & eggs'); assert.equal(p.said.at(-1).text, 'Bakery and Dairy & eggs traded places'); const order = async () => (await s.sam('GET', '/api/stores')).find((x) => x.id === shop.id).order; assert.ok((await order()).indexOf('Bread') < (await order()).indexOf('Milk & cream')); w = await p.act('shopMap'); assert.deepEqual(heads(w), ['Fresh produce', 'Bakery', 'Dairy & eggs']); await clear(); p.end();
});

test('stores, duplicates, another device', async () => {
  const p = await phone(); await p.act('settings'); await p.act('page', undefined, 'stores'); let w = await p.act('newShop', undefined, undefined, { shop: 'Corner shop' }); w = await p.use(w.line('Corner shop').act); const areas = () => w.screen.sheet.parts.filter((x) => x.part === 'line').map((x) => x.title); assert.equal(areas()[0], 'Fresh produce'); assert.match(w.screen.sheet.parts[0].text, /most shops have/); w = await p.use(w.screen.sheet.parts.find((x) => x.title === 'Meat & seafood').keys[0].act); assert.equal(areas()[0], 'Meat & seafood'); assert.match(w.screen.sheet.parts[0].text, /order you made/); const shop = (await s.sam('GET', '/api/stores')).find((x) => x.name === 'Corner shop'); assert.equal(shop.order[0], 'Beef & lamb'); assert.ok(shop.orderAt);
  await p.act('close'); await s.sam('POST', '/api/list', { name: 'Apples' }); await s.sam('POST', '/api/list', { name: 'Lamb chops' }); await p.do('wake'); await p.rest(); w = await p.act('tab', undefined, 'shop'); assert.equal(w.screen.by_title[0].word, 'Corner shop'); assert.equal(heads(w)[0], 'Meat & seafood');
  await s.sam('POST', '/api/items', { name: 'Yoghurt', qty: 2 }); await s.sam('POST', '/api/items', { name: 'Yogurt', qty: 1 }); await p.act('settings'); w = await p.act('page', undefined, 'duplicates'); const card = w.screen.sections.find((x) => x.parts.some((y) => y.title === 'Yogurt')); assert.equal(card.title, 'Almost the same spelling'); const keep = card.parts.at(-1).buttons.find((b) => b.label === 'Keep Yoghurt'); assert.ok(keep.act.ask); await p.use(keep.act); const y = (await s.sam('GET', '/api/items')).filter((i) => /yog/i.test(i.name)); assert.deepEqual(y.map((i) => [i.name, i.qty, i.aliases]), [['Yoghurt', 3, ['Yogurt']]]);
  w = await p.act('page', undefined, 'server'); await p.act('pairing'); w = await p.act('makeCode', undefined, undefined, { device: 'Tablet', address: s.url }); const code = w.screen.sheet.parts[0].text; assert.match(code, /^TP1-/); await p.act('close'); const q = new Phone(); await q.do('start', { kept: {} }); await q.do('link', { text: `${s.url}/?pair=${encodeURIComponent(code)}` }); w = await q.act('connect'); assert.equal(w.key, 'shop'); w = await p.act('page', undefined, 'server'); const tablet = w.line('Tablet'); assert.match(tablet.note, /^Last used \d+ [A-Z][a-z]{2} 20\d\d$/); await p.use(tablet.keys[0].act); await q.do('wake'); await q.rest(); w = await q.see(); assert.match(w.parts[0].text, /does not know this device/); p.end(); q.end();
});
