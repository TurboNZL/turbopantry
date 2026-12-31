/** A list brought over from another app (a PDF): it is read and shown first, and saved only when the person says so. */
import type { IncomingMessage, ServerResponse } from 'node:http';
import { GROUP_SECTIONS, guessCategory, itemKey, sectionOf } from '@turbopantry/shared';
import { atomically, type Db, type User } from './db.ts';
import type { Hub } from './events.ts';
import { json, readJson } from './http.ts';
import { readListPdf, type PdfList, type PdfThing } from './import/list-pdf.ts';
import { createItem, getItemByKey } from './items.ts';
import { addToList } from './list.ts';

const MOST_BYTES = 5 * 1024 * 1024;
const HEADINGS: [RegExp, string][] = [
  [/frozen|freezer/i, 'Frozen'], [/bever|drink/i, 'Drinks'], [/produce|fruit|veg/i, 'Fresh produce'], [/meat|seafood|butcher/i, 'Meat & seafood'], [/dairy|chilled/i, 'Dairy & eggs'], [/bak|bread/i, 'Bakery'],
  [/snack|confection/i, 'Snacks'], [/house|clean|laundry|toilet|health|personal|pet|baby/i, 'Household'], [/pantry|canned|condiment|spice|grain|pasta|breakfast|cereal/i, 'Pantry'],
];
const USUAL: Record<string, string> = { 'Fresh produce': 'Vegetables', Drinks: 'Water & soft drinks', Household: 'Cleaning', Pantry: 'Sauces & condiments' };

/** Its place in the shop: what the name says, unless the other app had it under another heading. */
export function groupFor(name: string, heading: string): string {
  const guess = guessCategory(name), section = HEADINGS.find(([re]) => re.test(heading))?.[1];
  if (!section || sectionOf(guess) === section) return guess;
  return USUAL[section] ?? GROUP_SECTIONS.find((s) => s.section === section)!.groups[0]!;
}

/** What would happen to each: whether it is known here already, and whether it is on the list now. */
function marked(db: Db, list: PdfList) {
  const open = db.prepare('SELECT 1 FROM list_items WHERE item_id = ? AND checked = 0');
  return { title: list.title, things: list.things.map((t) => { const item = getItemByKey(db, itemKey(t.name)); return { ...t, known: !!item, listed: !!item && !!open.get(item.id) }; }) };
}

/** What is not crossed off goes on the list; what is crossed off is only made known. A note is remembered for the next time. Doing it twice changes nothing. */
export function bring(db: Db, things: PdfThing[], user: string): { added: number; remembered: number } {
  return atomically(db, () => {
    let added = 0, remembered = 0;
    for (const t of things) {
      const { item, existed } = createItem(db, { name: t.name, category: groupFor(t.name, t.heading), unit: t.unit, tracked: !t.crossed });
      if (t.note) db.prepare('INSERT INTO item_notes (item_id, note) VALUES (?, ?) ON CONFLICT (item_id) DO UPDATE SET note = excluded.note').run(item.id, t.note);
      if (!t.crossed && !db.prepare('SELECT 1 FROM list_items WHERE item_id = ? AND checked = 0').get(item.id)) { addToList(db, { itemId: item.id, qty: t.qty, unit: t.unit ?? item.unit, note: t.note }, user); added++; }
      else if (!existed) remembered++;
    }
    return { added, remembered };
  });
}

const text = (v: unknown, most: number) => (typeof v === 'string' ? v.replace(/\s+/g, ' ').trim().slice(0, most) : '');
function things(v: unknown): PdfThing[] | null {
  if (!Array.isArray(v) || !v.length || v.length > 1000) return null;
  const out: PdfThing[] = [];
  for (const t of v as Record<string, unknown>[]) {
    const name = text(t?.name, 100); if (!name) return null;
    out.push({ name, heading: text(t.heading, 100), qty: typeof t.qty === 'number' && Number.isFinite(t.qty) && t.qty > 0 ? t.qty : null, unit: text(t.unit, 20) || null, note: text(t.note, 200), crossed: t.crossed === true });
  }
  return out;
}

export async function bringRoutes(path: string, m: string, req: IncomingMessage, res: ServerResponse, db: Db, user: User, hub: Hub): Promise<boolean> {
  if (path === '/api/list/pdf' && m === 'POST') { // the file's bytes in the body; nothing is saved
    const chunks: Buffer[] = []; let size = 0;
    for await (const c of req as AsyncIterable<Buffer>) { size += c.length; if (size > MOST_BYTES) { json(res, 413, { error: 'That file is too large (5 MB at most).' }); return true; } chunks.push(c); }
    const bytes = Buffer.concat(chunks);
    if (bytes.subarray(0, 5).toString('latin1') !== '%PDF-') { json(res, 400, { error: 'That file is not a PDF.' }); return true; }
    let list: PdfList;
    try { list = await readListPdf(bytes); } catch { json(res, 400, { error: 'That PDF could not be read.' }); return true; }
    if (!list.things.length) { json(res, 400, { error: 'No list was found in that PDF. It needs to be the list itself, exported as a PDF, not a picture of it.' }); return true; }
    json(res, 200, marked(db, list)); return true;
  }
  if (path === '/api/list/bring' && m === 'POST') {
    const some = things((await readJson(req) as { things?: unknown }).things);
    if (!some) { json(res, 400, { error: 'There is nothing to add.' }); return true; }
    const out = bring(db, some, user.name);
    hub.send('items', user.name); hub.send('list', user.name);
    json(res, 200, out); return true;
  }
  return false;
}
