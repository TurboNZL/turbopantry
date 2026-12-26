import type { IncomingMessage, ServerResponse } from 'node:http';
import { addDeviceToken, type Db, type User } from './db.ts';
import { json, readJson } from './http.ts';

/**
 * Pairing codes (`TP1-` + base64url of {u: address, t: token, i/s: Cloudflare Access service token}), made HERE so that one can never leave out what the phone needs. A
 * browser passes Cloudflare Access with the person's own sign-in and never learns the service token, so a code made from what the browser knew was silently useless
 * behind Access. The token is kept per account and tried against the address before a code is handed out. The same way as TurboKeep's `pair.ts`.
 */
export interface Access { id: string; secret: string }
export const getAccess = (db: Db, userId: number): Access => { const r = db.prepare('SELECT access_id AS id, access_secret AS secret FROM users WHERE id = ?').get(userId) as Access | undefined; return { id: r?.id ?? '', secret: r?.secret ?? '' }; };
export const setAccess = (db: Db, userId: number, a: Access) => { db.prepare('UPDATE users SET access_id = ?, access_secret = ? WHERE id = ?').run(a.id, a.secret, userId); };
/** Did this request come through Cloudflare Access? (it adds these to everything it lets through) */
const cameThroughAccess = (req: IncomingMessage) => !!(req.headers['cf-access-jwt-assertion'] || req.headers['cf-access-authenticated-user-email']);
export const pairCode = (address: string, token: string, a: Access): string => `TP1-${Buffer.from(JSON.stringify({ u: address, t: token, ...(a.id && a.secret ? { i: a.id, s: a.secret } : {}) })).toString('base64url')}`;
/** http(s)://host[:port] with nothing after it, or null */
export function cleanAddress(v: unknown): string | null { try { const u = new URL(String(v ?? '').trim()); return /^https?:$/.test(u.protocol) && u.host && !u.username ? u.origin : null; } catch { return null; } }

/** Asks the address for its health the way a phone would. `refused`: Access answered instead of TurboPantry. `unknown`: no usable answer from here, which does not mean the phone will not reach it. */
export async function tryAddress(address: string, a: Access): Promise<'ok' | 'refused' | 'unknown'> {
  try {
    const r = await fetch(`${address}/api/health`, { headers: a.id && a.secret ? { 'CF-Access-Client-Id': a.id, 'CF-Access-Client-Secret': a.secret } : {}, redirect: 'manual', signal: AbortSignal.timeout(8000) });
    if (r.status === 200) return ((await r.json().catch(() => null)) as { name?: string } | null)?.name === 'TurboPantry' ? 'ok' : 'unknown';
    return r.status === 401 || r.status === 403 || /cloudflareaccess\.com|\/cdn-cgi\/access/.test(r.headers.get('location') ?? '') ? 'refused' : 'unknown';
  } catch { return 'unknown'; }
}

export async function pairRoutes(path: string, m: string, req: IncomingMessage, res: ServerResponse, db: Db, user: User): Promise<boolean> {
  if (path !== '/api/access' && path !== '/api/pair') return false;
  const bad = (msg: string, status = 400, code?: string) => { json(res, status, { error: msg, ...(code ? { code } : {}) }); return true; };
  if (path === '/api/access' && m === 'GET') { json(res, 200, { set: !!getAccess(db, user.id).id }); return true; } // the secret is never sent back, except inside a code
  if (m !== (path === '/api/access' ? 'PUT' : 'POST')) return bad('Method not allowed', 405);
  const b = (await readJson(req)) as Record<string, unknown> | null; const str = (k: string) => (typeof b?.[k] === 'string' ? (b[k] as string).trim().slice(0, 300) : '');
  const given = { id: str('accessId'), secret: str('accessSecret') };
  if ((given.id === '') !== (given.secret === '')) return bad('The service token has two parts: the client ID and the client secret.');
  if (path === '/api/access') { setAccess(db, user.id, given); json(res, 200, { set: !!given.id }); return true; }
  const address = cleanAddress(b?.address); if (!address) return bad('The address starts with http:// or https://');
  const access = given.id ? given : getAccess(db, user.id); const check = await tryAddress(address, access);
  const host = (() => { try { return new URL(address).host === req.headers.host; } catch { return false; } })();
  if (check === 'refused') return bad(access.id ? 'Cloudflare Access refused the service token. Check in Cloudflare that it still exists and that its policy is Service Auth.' : 'This address is behind Cloudflare Access. A phone needs a service token to get past it.', 409, 'access');
  // this very page came through Access at that address, and nothing here knows a service token: the code would be useless
  if (!access.id && host && cameThroughAccess(req)) return bad('This address is behind Cloudflare Access. A phone needs a service token to get past it.', 409, 'access');
  if (given.id) setAccess(db, user.id, given);
  json(res, 201, { code: pairCode(address, addDeviceToken(db, user.id, str('label') || 'Paired device'), access), access: !!access.id, check }); return true;
}
