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
    this.kept = kept; this.said = []; this.other = []; this.clock = Date.now(); this.waiting = []; this.flying = 0; this.queue = Promise.resolve();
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
  w = await p.act('signIn', undefined, undefined, { address: `${s.url}/`, token: s.token }); assert.equal(w.key, 'shopping'); assert.equal(p.kept.server.url, s.url); assert.equal(p.kept.user, 'Sam'); assert.ok(p.other.some((d) => d.do === 'listen')); p.end();
});

test('what stands in the way of connecting is said', async () => {
  let mode; const seen = []; const fake = createServer((q, r) => { seen.push(q.url); const json = (c, b) => { r.writeHead(c, { 'content-type': 'application/json' }); r.end(JSON.stringify(b)); };
    if (mode === 'access') { r.writeHead(302, { location: 'https://team.cloudflareaccess.com/login' }); return r.end('<html>'); } if (mode === 'page') return r.end('<html>'); if (mode === 'other') return json(200, { ok: true, name: 'TurboKeep' });
    json(q.url === '/api/health' ? 200 : 401, q.url === '/api/health' ? { ok: true, name: 'TurboPantry', version: mode } : { error: 'Wrong or missing token' }); });
  await new Promise((r) => fake.listen(0, '127.0.0.1', r)); const url = `http://127.0.0.1:${fake.address().port}`;
  const first = async (m, access = {}) => { mode = m; seen.length = 0; const p = new Phone(); await p.do('start', { kept: {} }); const w = await p.act('signIn', undefined, undefined, { address: url, token: 'x', ...access }); assert.equal(w.key, 'connect'); return [w.parts[0].text, w]; };
  assert.match((await first('access'))[0], /no service token in it/); assert.match((await first('access', { accessId: 'a', accessSecret: 'b' }))[0], /refused the service token/); assert.match((await first('page'))[0], /not TurboPantry/); assert.match((await first('other'))[0], /not TurboPantry/);
  const [t, w] = await first('v2026.10.8-2-gabcdef0'); assert.match(t, /runs TurboPantry 2026\.10\.8-2-gabcdef0, which is older.*needs 2026\.10\.17/); assert.ok(w.parts.some((x) => x.part === 'buttons' && x.buttons[0].label === 'Copy the command')); assert.deepEqual(seen, ['/api/health']);
  for (const v of ['v2026.10.17', 'v2026.12.5', 'dev', '1a2b3c4']) assert.match((await first(v))[0], /does not know this sign-in/); fake.close();
});

test('the shopping list and the pantry are two halves of one thing', async () => {
  const p = await phone(); let w = await p.type('2kg flour'); assert.equal(w.parts.length, 1); assert.equal(w.parts[0].title, 'Add “Flour” as a new item');
  w = await p.use(w.parts[0].act); assert.equal(w.screen.find.text, ''); assert.equal(w.line('Flour').amount.text, '2'); assert.equal(w.line('Flour').amount.unit, 'kg'); assert.equal(w.tabs[2].count, '1'); assert.equal(w.screen.sections[0].title, 'Flour & baking');
  w = await p.use(w.line('Flour').amount.more); assert.equal(w.line('Flour').amount.text, '3'); w = await p.use(w.line('Flour').amount.set, '2,5'); assert.equal(w.line('Flour').amount.text, '2½'); w = await p.use(w.line('Flour').amount.set, 'lots'); assert.equal(w.line('Flour').amount.text, '2½');
  p.heard(); w = await p.use(w.line('Flour').act); assert.equal(w.line('Flour'), undefined); assert.equal(w.tabs[2].count, undefined); const said = p.said.splice(0); assert.equal(said[0].text, 'Flour bought · 2½ kg added to the pantry');
  w = await p.act('tab', undefined, 'pantry'); assert.equal(w.line('Flour').amount.text, '2½'); await p.use(said[0].undo); w = await p.see(); assert.equal(w.line('Flour').amount.text, '0'); assert.equal(w.line('Flour').dim, true); w = await p.act('tab', undefined, 'shopping'); assert.equal(w.line('Flour').amount.text, '2½');
  // off the list without buying, and back
  w = await p.use(w.line('Flour').keys[0].act); assert.equal(w.line('Flour'), undefined); w = await p.use(p.said.splice(0)[0].undo); assert.equal(w.line('Flour').amount.text, '2½'); assert.equal((await s.sam('GET', '/api/items')).find((i) => i.name === 'flour').qty, 0); p.end();
});

test('the pantry: adding, out with undo, plenty, weights found by typing', async () => {
  const p = await phone(); await p.act('tab', undefined, 'pantry'); let w = await p.type('6 eggs'); w = await p.act('enter'); assert.deepEqual(p.heard(), ['Added Eggs']); assert.equal(w.line('Eggs').amount.text, '6');
  // three quick taps are three
  const more = w.line('Eggs').amount.more; await Promise.all([1, 2, 3].map(() => p.do('act', { act: more.act, of: more.of }))); assert.equal((await p.see()).line('Eggs').amount.text, '9'); await p.rest(); assert.equal((await s.sam('GET', '/api/items')).find((i) => i.name === 'eggs').qty, 9);
  w = await p.use(w.line('Eggs').keys[0].act); assert.equal(w.line('Eggs').amount.text, '0'); assert.equal(w.line('Eggs').keys[0].icon, 'undo2'); assert.ok(w.again > p.clock); w = await p.use(w.line('Eggs').keys[0].act); assert.equal(w.line('Eggs').amount.text, '9');
  w = await p.use(w.line('Eggs').keys[0].act); p.clock += 11_000; await p.do('tick'); w = await p.see(); assert.equal(w.line('Eggs').keys[0].icon, 'packageX'); assert.equal(w.line('Eggs').keys[0].enabled, false); await p.act('restock', [[(await s.sam('GET', '/api/items')).find((i) => i.name === 'eggs').id, 9]]);
  w = await p.act('show', undefined, 'have'); assert.equal(w.line('Eggs'), undefined); w = await p.act('show', undefined, 'have'); p.heard();
  w = await p.use(w.line('Eggs').keys[1].act); assert.equal(w.screen.sheet.title, 'Add Eggs?'); w = await p.use(w.screen.sheet.parts[2].act); assert.equal(w.screen.sheet, undefined); assert.deepEqual(p.heard(), ['Eggs is on the list · pantry set to none']); assert.equal(w.line('Eggs').amount.text, '0');
  await p.type('1500 g chicken breast'); await p.act('enter'); await p.type('chives'); await p.act('enter'); await p.act('tab', undefined, 'shopping'); w = await p.type('750 ch'); assert.equal(w.parts[0].title, 'Chicken Breast'); assert.equal(w.parts[0].value, '750 g'); w = await p.type('2 ch'); assert.equal(w.parts.length, 3); await p.type('750 ch'); w = await p.act('enter'); assert.match(w.screen.sheet.title, /Chicken/); w = await p.act('plenty', 'keep'); assert.equal(w.line('Chicken Breast').amount.text, '750');
  w = await p.act('browse'); assert.equal(w.line('Eggs').value, 'on the list'); assert.equal(w.line('Chives').mark, 'good'); await p.do('back'); assert.equal((await p.see()).screen.title, 'Shopping'); p.end();
});

test('one item in all its settings', async () => {
  const p = await phone(); await p.act('tab', undefined, 'pantry'); await p.type('milk'); await p.act('enter'); let w = await p.see(); w = await p.use(w.line('Milk').act); let f = w.screen.sheet; const part = (l) => w.screen.sheet.parts.find((x) => x.label === l); const mode = () => w.screen.sheet.parts.find((x) => x.part === 'choices');
  w = await p.use(mode().act, 'weight'); assert.equal(part('Usual amount to buy').amount.unit, 'g'); w = await p.use(part('Measured in').act, 'l'); w = await p.use(part('Usual amount to buy').amount.set, '2'); w = await p.act('form', ['more']); w = await p.use(part('Keep at least').amount.set, '1'); w = await p.use(part('Kept in').act, 'Fridge'); w = await p.use(part("Can't run out").act, true); w = await p.act('form', ['alias'], undefined, { alias: 'Blue top' }); assert.ok(w.screen.sheet.parts.some((x) => x.title === 'Blue top'));
  assert.equal(w.screen.sheet.key, f.key, 'still the same sheet'); w = await p.act('saveItem', undefined, undefined, { name: 'Whole milk', cup: '', alias: '' }); assert.equal(w.screen.sheet, undefined);
  let it = (await s.sam('GET', '/api/items')).find((i) => i.name === 'Whole milk'); assert.deepEqual([it.unit, it.mode, it.defaultQty, it.minQty, it.place, it.essential, it.aliases], ['l', 'weight', 2, 1, 'Fridge', true, ['Blue top']]); assert.equal(w.line('Whole Milk').icon, 'pin');
  // it cannot run out: out of the pantry is onto the list
  w = await p.use(w.line('Whole Milk').keys[0].act); assert.ok((await s.sam('GET', '/api/list')).some((e) => e.name === 'Whole milk')); assert.ok(w.line('Whole Milk').keys[1].on);
  // a name another item has is refused, and the sheet stays open with the reason
  await p.type('cream'); await p.act('enter'); w = await p.act('item', (await s.sam('GET', '/api/items')).find((i) => i.name === 'cream').id); w = await p.act('saveItem', undefined, undefined, { name: 'Milk, whole' }); assert.match(w.screen.sheet.parts[0].text, /already/); w = await p.act('close'); assert.equal(w.screen.sheet, undefined); p.end();
});

test('a recipe: written, scaled, shopped for, cooked, put back', async () => {
  const p = await phone(); await p.act('tab', undefined, 'recipes'); let w = await p.act('write'); assert.equal(w.key.split(' ')[0], 'edit'); w = await p.act('saveRecipe', undefined, undefined, { title: '' }); assert.equal(w.parts[0].text, 'A recipe needs a title.');
  const form = { title: 'Pancakes', servings: '4', prep: '5', cook: '15', tags: 'Breakfast, sweet', ingredients: '# Batter\n250 g plain flour\n2 pancake eggs\n300 ml oat drink\n# Pan\nbutter for frying', steps: '1. Whisk 250 g plain flour and the oat drink.\n2. Fry for 2-3 minutes.\n\nServe', notes: '' };
  w = await p.act('saveRecipe', undefined, undefined, form); assert.match(w.key, /^recipe \d+$/); const id = Number(w.key.split(' ')[1]); let r = await s.sam('GET', `/api/recipes/${id}`); assert.deepEqual([r.servings, r.totalMinutes, r.tags, r.steps.length, r.ingredients.length], [4, 20, ['breakfast', 'sweet'], 3, 4]); assert.ok(r.ingredients.every((i) => i.itemId), 'every line is linked');
  assert.equal(w.parts.find((x) => x.part === 'step').spans.map((x) => x.text).join(''), 'Whisk 250 g plain flour and the oat drink.'); const n = () => w.parts.find((x) => x.part === 'number'); assert.equal(n().amount.unit, 'servings');
  w = await p.use(n().amount.set, '8'); assert.equal(w.line('plain flour').lead, '500 g'); assert.equal(w.parts.find((x) => x.part === 'step').spans.map((x) => x.text).join(''), 'Whisk 500 g plain flour and the oat drink.');
  const linked = Object.fromEntries((await s.sam('GET', '/api/items')).map((i) => [i.id, i])); const flour = r.ingredients[0].itemId; for (const e of await s.sam('GET', '/api/list')) await s.sam('DELETE', `/api/list/${e.id}`); await s.sam('POST', '/api/stock/adjust', { changes: [{ itemId: flour, delta: linked[flour].unit === 'kg' ? 0.2 : 200 }] }); await p.do('event', { topic: 'items', by: 'Sam', seen: true }); await p.rest();
  p.heard(); w = await p.see(); assert.equal(w.screen.foot[0].label, 'Add 4 to the list'); w = await p.use(w.screen.foot[0].act); assert.match(p.heard()[0], /^Added 4 to the list/); const list = await s.sam('GET', '/api/list'); const line = list.find((e) => e.itemId === flour); assert.equal(line.unit === 'kg' ? line.qty * 1000 : line.qty, 300, 'only what is missing');
  // a timer
  const span = w.parts.filter((x) => x.part === 'step')[1].spans.find((x) => x.act); assert.equal(span.text, '2-3 minutes'); w = await p.use(span.act); assert.equal(w.running[0].value, '2:30'); assert.equal(p.other.filter((d) => d.do === 'alarm').pop().at, p.clock + 150_000); p.clock += 60_500; w = await p.see(); assert.equal(w.running[0].value, '1:30'); w = await p.act('pause', w.running[0].keys[0].act.of); p.clock += 60_000; w = await p.see(); assert.equal(w.running[0].value, '1:30'); w = await p.use(w.running[0].keys[0].act); p.clock += 91_000; await p.do('tick'); assert.ok(p.other.some((d) => d.do === 'ring' && d.text === 'Timer done: 2½ min · Pancakes')); w = await p.see(); assert.equal(w.running[0].value, 'Done'); w = await p.act('stop', w.running[0].keys.at(-1).act.of); assert.equal(w.running.length, 0);
  // cooking view
  w = await p.use(w.screen.tools[0].act); assert.equal(w.screen.full, true); w = await p.use(w.screen.foot[2].act); assert.equal(w.screen.foot[1].label, 'Step 2 of 3'); assert.equal(w.screen.look, 'step 1'); await p.do('back'); w = await p.see(); assert.equal(w.key, `recipe ${id}`);
  // cooked: the flour goes, and comes back
  w = await p.act('servings', [id], '4'); w = await p.use(w.screen.foot[1].act); const row = w.screen.sheet.parts.find((x) => x.label === 'Flour'); assert.equal(row.amount.text, '0'); w = await p.use(row.amount.set, linked[flour].unit === 'kg' ? '0.05' : '50'); w = await p.use(w.screen.sheet.foot[0].act); assert.equal(w.screen.sheet.title, 'Done'); const now = async () => (await s.sam('GET', '/api/items')).find((i) => i.id === flour).qty; const cooked = await now(); assert.ok(cooked === 50 || cooked === 0.05); w = await p.use(w.screen.sheet.foot[0].act); assert.ok([200, 0.2].includes(await now())); assert.equal(w.screen.sheet, undefined);
  // groups, then an edit that keeps the links of the lines that stay
  w = await p.act('groups', id); await p.act('newGroup', undefined, undefined, { group: 'Weekend' }); w = await p.see(); w = await p.use(w.screen.sheet.parts[0].act); assert.equal(w.screen.sheet.parts[0].ticked, true); await p.act('close'); assert.equal((await s.sam('GET', '/api/recipe-groups'))[0].count, 1);
  w = await p.act('write', id); const text = w.parts.find((x) => x.field?.id === 'ingredients').field.text; assert.ok(text.startsWith('# Batter\n250 g plain flour')); w = await p.act('saveRecipe', undefined, undefined, { ingredients: text.replace('2 pancake eggs', '3 pancake eggs') }); r = await s.sam('GET', `/api/recipes/${id}`); assert.equal(r.ingredients[1].quantity, 3); assert.equal(r.ingredients[0].itemId, flour); assert.deepEqual(r.groupIds.length, 1); assert.equal(r.title, 'Pancakes'); assert.equal(w.depth, 1);
  await p.do('back'); w = await p.type('flour panc'); assert.equal(w.parts.filter((x) => x.part === 'tile').length, 1); w = await p.act('deleteRecipe', id); assert.equal((await s.sam('GET', '/api/recipes')).length, 0); p.end();
});

test('importing pasted text, with its lines matched to the pantry', async () => {
  const p = await phone(); await s.sam('POST', '/api/items', { name: 'Fettuccine pasta', unit: 'g' }); await s.sam('POST', '/api/items', { name: 'Parmesan', unit: 'g' }); await p.do('wake'); await p.rest();
  await p.do('link', { text: 'Creamy pasta 🍝\nIngredients:\n500 g pasta\n1 cup grated parmesan\n2 zebra carrots\nMethod:\nBoil the pasta for 10 minutes\nServe with parmesan' }); await p.rest(); let w = await p.see(); assert.equal(w.screen.title, 'Import a recipe'); const pick = (l) => w.parts.find((x) => x.part === 'pick' && x.label === l); assert.equal(pick('1 cup grated parmesan').on, String((await s.sam('GET', '/api/items')).find((i) => i.name === 'Parmesan').id));
  assert.equal(pick('500 g pasta').options[0].label, 'Fettuccine Pasta (more specific)'); w = await p.use(pick('500 g pasta').act, 'new'); assert.equal(pick('500 g pasta').on, 'new'); w = await p.act('saveRecipe', undefined, undefined, { title: 'Creamy pasta' }); assert.match(w.key, /^recipe/); const items = await s.sam('GET', '/api/items'); assert.deepEqual(['Pasta', 'Zebra Carrots'].map((n) => items.filter((i) => i.name === n).length), [1, 1]);
  await p.do('link', { text: 'Look at this http://127.0.0.1:9/recipe' }); await p.rest(); w = await p.see(); assert.equal(w.screen.title, 'Import a recipe'); assert.equal(w.parts[0].tone, 'bad', 'the reason is there'); assert.ok(w.parts.some((x) => x.field?.id === 'url')); p.end();
});

test('recipes are found by an ingredient nobody opened on this phone', async () => {
  await s.sam('POST', '/api/recipes', { title: 'Winter soup', ingredients: [{ raw: '1 swede & leek', name: 'swede & leek' }], steps: [] }); const p = await phone(); await p.act('tab', undefined, 'recipes'); const tiles = (w) => w.parts.filter((x) => x.part === 'tile').map((x) => x.title);
  assert.deepEqual(tiles(await p.type('swede & l')), ['Winter soup']); assert.deepEqual(tiles(await p.type('no such thing')), []); assert.ok(tiles(await p.type('')).length > 1); p.end();
});

test('two phones, a lost connection and a restart', async () => {
  const p = await phone(); await p.act('set', 'notify', true); await s.alex('POST', '/api/list', { name: 'Bananas' }); await s.alex('POST', '/api/list', { name: 'Bread rolls' }); await p.do('event', { topic: 'list', by: 'Alex', seen: false }); await p.rest(); assert.equal(p.other.find((d) => d.do === 'notify').text, 'Alex added Bananas and Bread Rolls');
  let w = await p.act('tab', undefined, 'shopping'); assert.ok(w.line('Bananas')); await s.down();
  p.heard(); await p.do('act', { act: w.line('Bananas').act.act, of: w.line('Bananas').act.of }); assert.equal((await p.see()).line('Bananas'), undefined, 'at once'); await p.rest(); w = await p.see(); assert.ok(w.line('Bananas'), 'and back, because it was not saved'); assert.match(p.heard()[0], /could not be reached/); const had = w.line('Bananas').amount.text; w = await p.use(w.line('Bananas').amount.more); assert.equal(w.line('Bananas').amount.text, had); assert.match(w.parts[0].text, /This is what was here last/);
  const again = new Phone(structuredClone(p.kept)); await again.do('start', { kept: again.kept }); assert.ok((await again.see()).line('Bananas'), 'there before any answer'); await again.rest(); await s.up(); await again.do('event', { topic: 'open' }); await again.rest(); w = await again.see(); assert.ok(w.line('Bananas')); assert.ok(!w.parts.some((x) => x.tone === 'warn'));
  w = await again.act('disconnect'); assert.equal(w.key, 'connect'); assert.deepEqual(Object.keys(again.kept).sort(), ['settings']); p.end(); again.end();
});

test('stores, duplicates, another device', async () => {
  const p = await phone(); await p.act('tab', undefined, 'settings'); await p.act('page', undefined, 'stores'); let w = await p.act('newShop', undefined, undefined, { shop: 'Corner shop' }); w = await p.use(w.line('Corner Shop')?.act ?? w.line('Corner shop').act); const first = w.screen.sheet.parts.filter((x) => x.part === 'line'); assert.equal(first[0].title, 'Fruit'); w = await p.use(first[1].keys[0].act); assert.equal(w.screen.sheet.parts.filter((x) => x.part === 'line')[0].title, 'Vegetables'); const shop = (await s.sam('GET', '/api/stores'))[0]; assert.equal(shop.order[0], 'Vegetables');
  await p.act('close'); await s.sam('POST', '/api/list', { name: 'Apples' }); await s.sam('POST', '/api/list', { name: 'Carrots' }); await p.do('wake'); await p.rest(); await p.act('tab', undefined, 'shopping'); w = await p.act('store', shop.id); assert.equal(w.screen.sections.find((x) => x.set === 'lines').title, 'Vegetables');
  await s.sam('POST', '/api/items', { name: 'Yoghurt', qty: 2 }); await s.sam('POST', '/api/items', { name: 'Yogurt', qty: 1 }); await p.act('tab', undefined, 'settings'); w = await p.act('page', undefined, 'duplicates'); const card = w.screen.sections.find((x) => x.parts.some((y) => y.title === 'Yogurt')); assert.equal(card.title, 'Almost the same spelling'); const keep = card.parts.at(-1).buttons.find((b) => b.label === 'Keep Yoghurt'); assert.ok(keep.act.ask); await p.use(keep.act); const y = (await s.sam('GET', '/api/items')).filter((i) => /yog/i.test(i.name)); assert.deepEqual(y.map((i) => [i.name, i.qty, i.aliases]), [['Yoghurt', 3, ['Yogurt']]]);
  w = await p.act('page', undefined, 'server'); await p.act('pairing'); w = await p.act('makeCode', undefined, undefined, { device: 'Tablet', address: s.url }); const code = w.screen.sheet.parts[0].text; assert.match(code, /^TP1-/); await p.act('close'); const q = new Phone(); await q.do('start', { kept: {} }); await q.do('link', { text: `${s.url}/?pair=${encodeURIComponent(code)}` }); w = await q.act('connect'); assert.equal(w.key, 'shopping'); w = await p.act('page', undefined, 'server'); const tablet = w.line('Tablet'); assert.match(tablet.note, /^Last used \d+ [A-Z][a-z]{2} 20\d\d$/); await p.use(tablet.keys[0].act); await q.do('wake'); await q.rest(); w = await q.see(); assert.match(w.parts[0].text, /does not know this device/); p.end(); q.end();
});
