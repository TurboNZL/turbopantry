import type { IncomingMessage, ServerResponse } from 'node:http';
import { atomically, type Db, type User } from './db.ts';
import type { Hub } from './events.ts';
import { json, readJson } from './http.ts';
import { adjustStock, getItem, ItemError } from './items.ts';
import { addToList, getEntry, topUpEssentials, updateEntry } from './list.ts';

/**
 * What the native app needs to know what is probably in the house and how a shop is walked. The server keeps FACTS only (when something was bought, what a person said,
 * what was cooked, the ticks of a trip); what follows from them is worked out in the core (native/core: kitchen.rs, walk.rs).
 */
type State = 'have' | 'low' | 'out';
const STATES = ['have', 'low', 'out'];
interface Word { state: State; why: string; at: string }
export interface Known { itemId: number; bought: string[]; said: Word | null; used: Word | null }
const isObj = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

export function known(db: Db): Known[] {
  const all = new Map<number, Known>(); const of = (id: number) => { let k = all.get(id); if (!k) all.set(id, (k = { itemId: id, bought: [], said: null, used: null })); return k; };
  const outs = new Map<number, string[]>();
  for (const r of db.prepare("SELECT l.item_id, l.reason, l.created_at FROM stock_log l JOIN items i ON i.id = l.item_id WHERE l.reason IN ('bought','untick','out','undo out') ORDER BY l.id").all() as { item_id: number; reason: string; created_at: string }[]) {
    const k = of(r.item_id); const o = outs.get(r.item_id) ?? []; outs.set(r.item_id, o);
    if (r.reason === 'bought') k.bought.push(r.created_at); else if (r.reason === 'untick') k.bought.pop(); else if (r.reason === 'out') o.push(r.created_at); else o.pop();
  }
  for (const [id, o] of outs) if (o.length) of(id).said = { state: 'out', why: '', at: o.at(-1)! }; // "mark as out" on the web is somebody saying so
  for (const r of db.prepare('SELECT item_id, person, state, why, at FROM item_states').all() as { item_id: number; person: number; state: State; why: string; at: string }[]) { const k = of(r.item_id), w = { state: r.state, why: r.why, at: r.at }; if (!r.person) k.used = w; else if (!k.said || k.said.at <= r.at) k.said = w; }
  for (const k of all.values()) k.bought = k.bought.slice(-12);
  return [...all.values()];
}
const trips = (db: Db) => (db.prepare('SELECT store_id, at, ticks FROM (SELECT *, row_number() OVER (PARTITION BY store_id ORDER BY at DESC) AS n FROM trips) WHERE n <= 12 ORDER BY at').all() as { store_id: number | null; at: string; ticks: string }[]).map((r) => ({ storeId: r.store_id, at: r.at, ticks: JSON.parse(r.ticks) as unknown }));

const time = (v: unknown): string | null => { const d = new Date(typeof v === 'string' || typeof v === 'number' ? v : NaN); return Number.isNaN(d.getTime()) || d.getTime() > Date.now() + 86_400_000 ? null : d.toISOString(); };

export async function kitchenRoutes(path: string, m: string, req: IncomingMessage, res: ServerResponse, db: Db, user: User, hub: Hub): Promise<boolean> {
  try { return await route(path, m, req, res, db, user, hub); } catch (e) { if (e instanceof ItemError) { json(res, e.status, { error: e.message }); return true; } throw e; }
}
async function route(path: string, m: string, req: IncomingMessage, res: ServerResponse, db: Db, user: User, hub: Hub): Promise<boolean> {
  const bad = (msg: string, status = 400) => { json(res, status, { error: msg }); return true; };
  if (path === '/api/kitchen' && m === 'GET') { json(res, 200, { items: known(db), trips: trips(db) }); return true; }

  // several at once, all or nothing: what somebody said, or what cooking probably used up, and exact amounts for what is counted. The answer is what undoes it.
  if (path === '/api/kitchen/states' && m === 'PUT') {
    const b = await readJson(req); const list = isObj(b) && Array.isArray(b.states) ? b.states : null, changes = isObj(b) && Array.isArray(b.changes) ? b.changes : [];
    if (!isObj(b) || !list || list.length > 300 || changes.length > 300) return bad('Send {"states": [{"itemId": 1, "state": "out", "person": true}]}.');
    const undo = b.undo === true, recipe = Number.isInteger(b.recipeId) ? (b.recipeId as number) : null;
    for (const s of list) if (!isObj(s) || !Number.isInteger(s.itemId) || !(s.state === null || STATES.includes(s.state as string))) return bad('Each state needs an itemId, and have, low, out or null.');
    for (const c of changes) if (!isObj(c) || !Number.isInteger(c.itemId) || typeof c.delta !== 'number' || !Number.isFinite(c.delta) || Math.abs(c.delta) > 1e7) return bad('Each change needs an itemId and a number delta.');
    const before: unknown[] = []; let applied: { itemId: number; delta: number }[] = [];
    atomically(db, () => {
      const stock: { itemId: number; delta: number }[] = [];
      for (const s of list as { itemId: number; state: State | null; person?: boolean; why?: string; at?: string }[]) {
        const it = getItem(db, s.itemId), person = s.person ? 1 : 0; if (!it) throw new ItemError(404, 'No such item.');
        const was = db.prepare('SELECT state, why, at FROM item_states WHERE item_id = ? AND person = ?').get(s.itemId, person) as Word | undefined; before.push({ itemId: s.itemId, person: !!person, state: was?.state ?? null, why: was?.why ?? '', at: was?.at });
        if (s.state === null) db.prepare('DELETE FROM item_states WHERE item_id = ? AND person = ?').run(s.itemId, person);
        else db.prepare('INSERT OR REPLACE INTO item_states (item_id, person, state, why, at) VALUES (?, ?, ?, ?, ?)').run(s.itemId, person, s.state, String(s.why ?? '').slice(0, 200), (undo && time(s.at)) || new Date().toISOString());
        // the web client only knows amounts: out is none, and what is there again gets its usual amount
        if (person && !undo && s.state === 'out' && it.qty > 0) stock.push({ itemId: it.id, delta: -it.qty });
        else if (person && !undo && s.state !== null && s.state !== 'out' && it.qty <= 0) { stock.push({ itemId: it.id, delta: it.defaultQty || 1 }); if (it.counted) db.prepare('UPDATE items SET counted = 0 WHERE id = ?').run(it.id); }
      }
      applied = adjustStock(db, [...stock, ...(changes as { itemId: number; delta: number }[])], undo ? 'undo' : recipe ? 'cooked' : 'said', user.name, recipe).applied;
    });
    const topped = topUpEssentials(db, user.name); json(res, 200, { states: before, changes: applied.map((a) => ({ itemId: a.itemId, delta: -a.delta })) });
    hub.send('kitchen', user.name); hub.send('items', user.name); if (topped) hub.send('list', user.name); return true;
  }

  // several lines at once, from a recipe
  if (path === '/api/list/many' && m === 'POST') {
    const b = await readJson(req); if (!isObj(b) || !Array.isArray(b.lines) || !b.lines.length || b.lines.length > 200 || !b.lines.every(isObj)) return bad('Send {"lines": [{"itemId": 1, "qty": 2, "unit": "kg"}]}.');
    const recipe = Number.isInteger(b.recipeId) ? (b.recipeId as number) : null; const added: unknown[] = [];
    atomically(db, () => { for (const l of b.lines as Record<string, unknown>[]) {
      const open = Number.isInteger(l.itemId) ? (db.prepare('SELECT id, qty FROM list_items WHERE item_id = ? AND checked = 0').get(l.itemId as number) as { id: number; qty: number | null } | undefined) : undefined;
      const qty = typeof l.qty === 'number' && Number.isFinite(l.qty) && l.qty >= 0 && l.qty <= 1e7 ? l.qty : null;
      const e = addToList(db, { ...(Number.isInteger(l.itemId) ? { itemId: l.itemId as number } : { name: typeof l.name === 'string' ? l.name : '' }), qty, unit: typeof l.unit === 'string' ? l.unit.slice(0, 20) : null }, user.name, recipe);
      added.push({ entry: e, was: open ? open.qty : undefined, isNew: !open });
    } });
    hub.send('list', user.name); hub.send('items', user.name); json(res, 201, { added }); return true;
  }

  // a finished shop: every ticked line is bought, and the ticks are kept to learn the order from. The phone makes the id, so sending it twice (a bad connection) does it once.
  if (path === '/api/trips' && m === 'POST') {
    const b = await readJson(req); const id = isObj(b) && typeof b.id === 'string' && /^[\w-]{8,64}$/.test(b.id) ? b.id : null, at = isObj(b) ? time(b.at) : null;
    if (!isObj(b) || !id || !at || !Array.isArray(b.ticks) || b.ticks.length > 500) return bad('Send {"id", "at", "storeId", "ticks": [{"entryId", "group", "at"}]}.');
    if (db.prepare('SELECT 1 FROM trips WHERE id = ?').get(id)) { json(res, 200, { bought: 0, again: true }); return true; }
    const store = Number.isInteger(b.storeId) && db.prepare('SELECT 1 FROM stores WHERE id = ?').get(b.storeId as number) ? (b.storeId as number) : null;
    const ticks = b.ticks.filter(isObj).map((t) => ({ entryId: Number(t.entryId), group: String(t.group ?? '').slice(0, 40), at: time(t.at) })).filter((t) => Number.isInteger(t.entryId) && t.at);
    const lines: number[] = [], when = at < new Date().toISOString() ? at : new Date().toISOString(); // a shop without a connection arrives later than it happened
    const date = db.prepare("UPDATE stock_log SET created_at = ? WHERE id = (SELECT MAX(id) FROM stock_log WHERE item_id = ? AND reason = 'bought')");
    atomically(db, () => {
      for (const t of ticks) { const e = getEntry(db, t.entryId); if (e && !e.checked && !lines.includes(e.id)) { updateEntry(db, e.id, { checked: true }, user.name); if (e.item_id) date.run(when, e.item_id); lines.push(e.id); } } // gone already: somebody else got it
      db.prepare('INSERT INTO trips (id, store_id, user, at, ticks, lines) VALUES (?, ?, ?, ?, ?, ?)').run(id, store, user.name, at, JSON.stringify(ticks.map((t) => [t.group, Date.parse(t.at!)])), JSON.stringify(lines));
    });
    hub.send('list', user.name); hub.send('items', user.name); hub.send('kitchen', user.name); json(res, 201, { bought: lines.length }); return true;
  }
  const one = /^\/api\/trips\/([\w-]{8,64})$/.exec(path);
  if (one && m === 'DELETE') {
    const t = db.prepare('SELECT lines FROM trips WHERE id = ?').get(one[1]!) as { lines: string } | undefined; if (!t) return bad('No such trip', 404);
    atomically(db, () => { for (const id of JSON.parse(t.lines) as number[]) if (getEntry(db, id)) updateEntry(db, id, { checked: false }, user.name); db.prepare('DELETE FROM trips WHERE id = ?').run(one[1]!); });
    hub.send('list', user.name); hub.send('items', user.name); hub.send('kitchen', user.name); json(res, 200, { ok: true }); return true;
  }
  return false;
}
