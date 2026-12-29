// The real TurboPantry server, run inside the page on a database in memory: the try-out behaves as the server does, and nothing leaves the browser.
import { createApp } from '../../../packages/server/src/app.ts';
import { addUser, openDb } from '../../../packages/server/src/db.ts';
import { Buffer } from 'buffer';
import { handlerOf } from './shim/http.ts';

export function startServer() {
  const db = openDb(':memory:'); const token = addUser(db, 'Sam');
  createApp({ db });
  const call = (method: string, path: string, headers: Record<string, string>, body: string | null): Promise<{ status: number; body: string }> =>
    new Promise((done) => {
      let status = 200;
      const req = { method, url: path, headers: Object.fromEntries(Object.entries(headers).map(([k, v]) => [k.toLowerCase(), v])), on() {}, async *[Symbol.asyncIterator]() { if (body) yield Buffer.from(body); } };
      const res = { headersSent: false, setHeader() {}, writeHead(s: number) { status = s; res.headersSent = true; }, write() {}, on() {}, end(out?: string) { done({ status, body: out ?? '' }); } };
      handlerOf()(req, res);
    });
  const api = async (method: string, path: string, body?: unknown) => { const r = await call(method, path, { authorization: `Bearer ${token}` }, body ? JSON.stringify(body) : null); const v = JSON.parse(r.body || '{}'); if (r.status >= 300) throw new Error(`${path}: ${v.error}`); return v; };
  return { token, call, api };
}
