import { copyFileSync, existsSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { DatabaseSync } from 'node:sqlite';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { createApp } from '../src/app.ts';
import { addUser, openDb, type Db } from '../src/db.ts';

const open: Server[] = []; const dirs: string[] = [];
async function serve(db: Db, who = 'Alex') {
  const token = addUser(db, who); const server = createApp({ db }); open.push(server); await new Promise<void>((r) => server.listen(0, '127.0.0.1', r)); const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const call = async (method: string, path: string, body?: unknown, headers: Record<string, string> = {}) => { const res = await fetch(base + path, { method, headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json', ...headers }, body: body === undefined ? undefined : JSON.stringify(body) }); return { status: res.status, body: (await res.json()) as any }; };
  return { base, call };
}
afterAll(async () => { for (const s of open) await new Promise<void>((r) => s.close(() => r())); for (const d of dirs) rmSync(d, { recursive: true, force: true }); });
/** The database as the released version left it. */
function old() { const d = mkdtempSync(join(tmpdir(), 'pantry-')); dirs.push(d); const f = join(d, 'turbopantry.db'); copyFileSync(new URL('./fixtures/filled-v2026.12.5.db', import.meta.url), f); return f; }

describe('a database filled by v2026.12.5', () => {
  it('is copied first, and nothing in it is changed or lost', () => {
    const file = old(); const dump = (db: DatabaseSync, cols?: Record<string, string[]>) => { const out: Record<string, unknown[]> = {}, names: Record<string, string[]> = {}; for (const { name } of db.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name").all() as { name: string }[]) { if (cols && !cols[name]) continue; names[name] = cols?.[name] ?? (db.prepare(`PRAGMA table_info(${name})`).all() as { name: string }[]).map((c) => c.name); out[name] = db.prepare(`SELECT ${names[name]!.join(', ')} FROM ${name} ORDER BY rowid`).all(); } return { out, names }; };
    const was = new DatabaseSync(file); const before = dump(was); const version = (was.prepare('PRAGMA user_version').get() as { user_version: number }).user_version; was.close();
    const db = openDb(file); expect(dump(db, before.names).out).toEqual(before.out); expect(before.out.items!.length).toBeGreaterThan(8); const now = (db.prepare('PRAGMA user_version').get() as { user_version: number }).user_version; db.close();
    const copy = `${file}.before-${now}`; expect(existsSync(copy)).toBe(true); const c = new DatabaseSync(copy); expect(dump(c).out).toEqual(before.out); expect((c.prepare('PRAGMA user_version').get() as { user_version: number }).user_version).toBe(version); c.close();
    openDb(file).close(); expect(existsSync(`${copy}.part`)).toBe(false);
  });
  it('knows what was bought when, what was marked as out, and what is counted', async () => {
    const { call } = await serve(openDb(old())); const items = (await call('GET', '/api/items')).body as any[]; const id = (n: string) => items.find((i) => i.name === n).id; const k = (await call('GET', '/api/kitchen')).body; const of = (n: string) => k.items.find((x: any) => x.itemId === id(n));
    expect(of('bread').bought.map((t: string) => t.slice(0, 10))).toEqual(['2026-11-01', '2026-11-07']); expect(of('butter').bought).toEqual([]); expect(of('milk').said.state).toBe('out');
    expect(Object.fromEntries(items.map((i) => [i.name, i.counted]))).toMatchObject({ 'plain flour': true, eggs: true, rice: true, salt: true, milk: false, bread: false, parsley: false });
  });
  it('keeps the kitchen and the shop map as they were built, and the web client\'s requests work', async () => {
    const { call } = await serve(openDb(old())); expect((await call('GET', '/api/layouts/pantry')).body.blocks[0]).toMatchObject({ id: 'fridge01', rot: 90, label: 'Fridge', h: 6 }); const [store] = (await call('GET', '/api/stores')).body; expect(store).toMatchObject({ name: 'Corner Shop', order: ['Bread', 'Fruit'], orderAt: null }); expect((await call('GET', `/api/layouts/store/${store.id}`)).body.blocks[0].w).toBe(4.5);
    const [line] = (await call('GET', '/api/list')).body; expect(line.name).toBe('cheese'); expect((await call('PUT', `/api/list/${line.id}`, { checked: true })).body.stock.delta).toBe(200); expect((await call('PUT', `/api/list/${line.id}`, { checked: false })).body.stock.delta).toBe(-200);
    const flour = (await call('GET', '/api/items')).body.find((i: any) => i.name === 'plain flour'); expect((await call('POST', '/api/stock/adjust', { changes: [{ itemId: flour.id, delta: -50 }], reason: 'manual' })).body.items[0].qty).toBe(700);
  });
});

describe('the kitchen', () => {
  let call: Awaited<ReturnType<typeof serve>>['call']; const id: Record<string, number> = {}; const qty = async (n: string) => (await call('GET', '/api/items')).body.find((i: any) => i.id === id[n]);
  beforeAll(async () => { ({ call } = await serve(openDb(':memory:'))); for (const [name, b] of Object.entries({ milk: {}, bread: {}, flour: { qty: 750, unit: 'g' } })) id[name] = (await call('POST', '/api/items', { name, ...b })).body.id; });
  const known = async (n: string) => (await call('GET', '/api/kitchen')).body.items.find((x: any) => x.itemId === id[n]);
  it('the first amount given for something on the list brings its unit along', async () => {
    await call('POST', '/api/list', { itemId: id.milk, qty: null }); const e = (await call('POST', '/api/list', { itemId: id.milk, qty: 2, unit: 'l' })).body; expect([e.qty, e.unit]).toEqual([2, 'l']); await call('DELETE', `/api/list/${e.id}`);
  });
  it('a shop: bought once however often it is sent, remembered with its ticks, and undone whole', async () => {
    const a = (await call('POST', '/api/list', { itemId: id.milk, qty: null })).body, b = (await call('POST', '/api/list', { itemId: id.bread, qty: null, stock: 'keep' })).body; expect(a.qty).toBeNull();
    const trip = { id: 'trip-0001', storeId: null, at: '2026-12-20T03:00:00Z', ticks: [{ entryId: a.id, group: 'Milk & cream', at: '2026-12-20T02:50:00Z' }, { entryId: b.id, group: 'Bread', at: '2026-12-20T02:55:00Z' }, { entryId: 999, group: 'Fruit', at: '2026-12-20T02:56:00Z' }] };
    expect(await call('POST', '/api/trips', trip)).toEqual({ status: 201, body: { bought: 2 } }); expect((await call('POST', '/api/trips', trip)).body).toEqual({ bought: 0, again: true }); expect((await call('GET', '/api/list')).body).toEqual([]); expect((await qty('milk')).qty).toBe(1); expect((await qty('bread')).qty).toBe(0);
    expect((await known('milk')).bought).toEqual(['2026-12-20T03:00:00.000Z']); expect((await known('bread')).bought.length).toBe(1); expect((await call('GET', '/api/kitchen')).body.trips).toEqual([{ storeId: null, at: '2026-12-20T03:00:00.000Z', ticks: [['Milk & cream', Date.parse('2026-12-20T02:50:00Z')], ['Bread', Date.parse('2026-12-20T02:55:00Z')], ['Fruit', Date.parse('2026-12-20T02:56:00Z')]] }]);
    expect((await call('DELETE', '/api/trips/trip-0001')).status).toBe(200); expect((await call('GET', '/api/list')).body.length).toBe(2); expect((await known('milk')).bought).toEqual([]); expect((await known('bread')).bought).toEqual([]); expect((await qty('milk')).qty).toBe(0); expect((await call('DELETE', '/api/trips/trip-0001')).status).toBe(404); expect((await call('POST', '/api/trips', { id: 'x' })).status).toBe(400);
  });
  it('what somebody says shows on the web as an amount, and what cooking suggests does not touch it', async () => {
    const said = await call('PUT', '/api/kitchen/states', { states: [{ itemId: id.milk, state: 'have', person: true }] }); expect((await qty('milk')).qty).toBe(1); expect((await known('milk')).said.state).toBe('have');
    const cooked = await call('PUT', '/api/kitchen/states', { states: [{ itemId: id.milk, state: 'low', person: false, why: 'Pancakes' }], changes: [{ itemId: id.flour, delta: -250 }], recipeId: 1 }); expect((await qty('flour')).qty).toBe(500); expect((await qty('milk')).qty).toBe(1); expect(await known('milk')).toMatchObject({ said: { state: 'have' }, used: { state: 'low', why: 'Pancakes' } });
    await call('PUT', '/api/kitchen/states', { ...cooked.body, undo: true }); expect((await qty('flour')).qty).toBe(750); expect((await known('milk')).used).toBeNull(); await call('PUT', '/api/kitchen/states', { ...said.body, undo: true }); expect((await qty('milk')).qty).toBe(0);
    expect((await call('PUT', '/api/kitchen/states', { states: [{ itemId: id.milk, state: 'low', person: false }, { itemId: 12345, state: 'out', person: true }] })).status).toBe(404); expect((await known('milk'))?.used ?? null).toBeNull(); expect((await call('PUT', '/api/kitchen/states', { states: [{ itemId: id.milk, state: 'maybe' }] })).status).toBe(400);
  });
  it('several lines at once: what was there and what is new', async () => {
    const r = (await call('POST', '/api/list/many', { recipeId: 1, lines: [{ itemId: id.milk, qty: 500, unit: 'ml' }, { itemId: id.flour, qty: 200, unit: 'g' }, { name: 'nutmeg' }] })).body.added; expect(r.map((x: any) => [x.entry.name, x.entry.qty, x.isNew])).toEqual([['milk', null, false], ['flour', 200, true], ['nutmeg', null, true]].map((x, i) => (i === 0 ? ['milk', 500, false] : x)));
  });
  it('an amount set by hand is one somebody keeps; an order set by hand knows when', async () => {
    expect((await qty('bread')).counted).toBe(false); await call('POST', '/api/stock/adjust', { changes: [{ itemId: id.bread, delta: 2 }], reason: 'manual' }); expect((await qty('bread')).counted).toBe(true); expect((await call('PUT', `/api/items/${id.bread}`, { counted: false })).body.counted).toBe(false);
    const s = (await call('POST', '/api/stores', { name: 'New' })).body; expect(s.orderAt).toBeNull(); expect((await call('PUT', `/api/stores/${s.id}`, { name: 'Newer' })).body.orderAt).toBeNull(); expect((await call('PUT', `/api/stores/${s.id}`, { order: ['Bread'] })).body.orderAt).toMatch(/^20/);
  });
});

describe('pairing codes', () => {
  it('hold the service token, and none is given when Access would refuse it', async () => {
    const access = createServer((q, r) => { if (q.headers['cf-access-client-id'] === 'good' && q.headers['cf-access-client-secret'] === 's') { r.writeHead(200, { 'content-type': 'application/json' }); r.end('{"ok":true,"name":"TurboPantry"}'); } else { r.writeHead(302, { location: 'https://team.cloudflareaccess.com/cdn-cgi/access/login' }); r.end(); } });
    open.push(access); await new Promise<void>((r) => access.listen(0, '127.0.0.1', r)); const address = `http://127.0.0.1:${(access.address() as AddressInfo).port}`; const { call, base } = await serve(openDb(':memory:')); const devices = async () => (await call('GET', '/api/devices')).body.length;
    expect((await call('GET', '/api/access')).body).toEqual({ set: false }); const no = await call('POST', '/api/pair', { address }); expect([no.status, no.body.code]).toEqual([409, 'access']); expect((await call('POST', '/api/pair', { address, accessId: 'bad', accessSecret: 's' })).body.error).toMatch(/refused/); expect(await devices()).toBe(0);
    const yes = await call('POST', '/api/pair', { address: `${address}/pantry?x=1`, accessId: 'good', accessSecret: 's', label: 'Phone' }); expect(yes.status).toBe(201); const held = JSON.parse(Buffer.from(yes.body.code.slice(4), 'base64url').toString()); expect(held).toMatchObject({ u: address, i: 'good', s: 's' }); expect((await fetch(`${base}/api/status`, { headers: { authorization: `Bearer ${held.t}` } })).status).toBe(200); expect(await devices()).toBe(1);
    expect((await call('POST', '/api/pair', { address })).body).toMatchObject({ access: true, check: 'ok' }); expect(JSON.stringify((await call('GET', '/api/access')).body)).toBe('{"set":true}'); await call('PUT', '/api/access', {}); expect((await call('GET', '/api/access')).body).toEqual({ set: false });
    expect((await call('POST', '/api/pair', { address: 'javascript:alert(1)' })).status).toBe(400); const plain = await call('POST', '/api/pair', { address: base }); expect(plain.body).toMatchObject({ access: false, check: 'ok' }); expect((await call('POST', '/api/pair', { address: base }, { 'cf-access-jwt-assertion': 'x' })).status).toBe(409); expect((await call('GET', '/api/health')).body.features).toEqual(['kitchen', 'pair', 'bring']);
  });
});
