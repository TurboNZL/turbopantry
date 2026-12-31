import { readFileSync } from 'node:fs';
import type { AddressInfo } from 'node:net';
import type { Server } from 'node:http';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { createApp } from '../src/app.ts';
import { addUser, openDb } from '../src/db.ts';
import { groupFor } from '../src/bring.ts';

describe('where a thing from another list belongs', () => {
  it('goes by its name, and by the other app when that disagrees', () => {
    expect(groupFor('Milk', 'Dairy')).toBe('Milk & cream');
    expect(groupFor('Crimblos', 'Other')).toBe('Other');
    expect(groupFor('Crimblos', 'Produce')).toBe('Vegetables');
    expect(groupFor('Onion rings', 'Frozen')).toBe('Frozen veg & fruit');
  });
});

let server: Server, base: string, token: string;
const call = async (method: string, path: string, body?: unknown) => { const r = await fetch(base + path, { method, headers: { authorization: `Bearer ${token}`, 'content-type': body instanceof Uint8Array ? 'application/pdf' : 'application/json' }, body: (body instanceof Uint8Array ? body : body && JSON.stringify(body)) as BodyInit }); return { status: r.status, v: await r.json() as any }; };

describe('bringing a list over', () => {
  beforeAll(async () => {
    const db = openDb(':memory:'); token = addUser(db, 'Alex');
    server = createApp({ db });
    await new Promise<void>((r) => server.listen(0, '127.0.0.1', r));
    base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  });
  afterAll(() => new Promise<void>((r) => server.close(() => r())));

  it('shows what is in it without saving anything, then saves what is confirmed, once', async () => {
    const read = await call('POST', '/api/list/pdf', readFileSync(new URL('./fixtures/list.pdf', import.meta.url)));
    expect(read.status).toBe(200);
    expect(read.v.things).toHaveLength(53);
    expect((await call('GET', '/api/items')).v).toEqual([]);

    const first = await call('POST', '/api/list/bring', { things: read.v.things });
    const open = read.v.things.filter((t: any) => !t.crossed).length;
    expect(first.v).toEqual({ added: open, remembered: 53 - open });
    const list = (await call('GET', '/api/list')).v;
    expect(list).toHaveLength(open);
    expect(list.find((e: any) => e.name === 'Milk').qty).toBe(3);
    expect(list.some((e: any) => e.name === 'Clangle')).toBe(false);
    const items = (await call('GET', '/api/items')).v;
    expect(items).toHaveLength(53);
    expect(items.find((i: any) => i.name === 'Bagels').category).toBe('Wraps, rolls & buns');

    expect((await call('POST', '/api/list/bring', { things: read.v.things })).v.added).toBe(0);
    expect((await call('GET', '/api/list')).v).toHaveLength(open);
    expect((await call('POST', '/api/list/pdf', readFileSync(new URL('./fixtures/list.pdf', import.meta.url)))).v.things.find((t: any) => t.name === 'Milk')).toMatchObject({ known: true, listed: true });
  });

  it('gives a thing its note back when it is listed again', async () => {
    const bagels = (await call('GET', '/api/items')).v.find((i: any) => i.name === 'Bagels');
    const added = (await call('POST', '/api/list', { itemId: bagels.id })).v;
    expect(added.note).toBe('Sesame');
    await call('PUT', `/api/list/${added.id}`, { note: 'Plain' });
    await call('DELETE', `/api/list/${added.id}`);
    expect((await call('POST', '/api/list', { itemId: bagels.id })).v.note).toBe('Plain');
  });

  it('says no to what is not a list', async () => {
    expect((await call('POST', '/api/list/pdf', new TextEncoder().encode('hello'))).status).toBe(400);
    expect((await call('POST', '/api/list/pdf', new TextEncoder().encode('%PDF-1.4 broken'))).status).toBe(400);
    expect((await call('POST', '/api/list/bring', { things: [] })).status).toBe(400);
  });
});
