// A throwaway TurboPantry server on 127.0.0.1 with one account ("Sam") and a second one ("Alex"), for tests. Its data goes with it.
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = fileURLToPath(new URL('../../packages/server', import.meta.url));
export async function startServer(port = 47990) {
  const data = mkdtempSync(join(tmpdir(), 'pantry-test-')); const env = { ...process.env, TURBOPANTRY_DATA: data, TURBOPANTRY_PORT: String(port), TURBOPANTRY_HOST: '127.0.0.1', TURBOPANTRY_UPDATE: '0', NODE_NO_WARNINGS: '1' };
  const node = (...a) => execFileSync('node', ['--experimental-strip-types', 'src/index.ts', ...a], { cwd: dir, env, encoding: 'utf8' });
  const [token, other] = ['Sam', 'Alex'].map((n) => node('add-user', n).trim().split('\n').pop());
  let child; const url = `http://127.0.0.1:${port}`;
  const up = async () => { child = spawn('node', ['--experimental-strip-types', 'src/index.ts'], { cwd: dir, env, stdio: ['ignore', 'ignore', 'inherit'] }); for (let i = 0; i < 100; i++) { try { if ((await fetch(`${url}/api/health`)).ok) return; } catch { /* not yet */ } await new Promise((r) => setTimeout(r, 100)); } throw new Error('the server did not start'); };
  const down = () => new Promise((r) => { child.once('exit', r); child.kill('SIGKILL'); });
  await up();
  const api = (who) => async (method, path, body) => { const r = await fetch(url + path, { method, headers: { authorization: `Bearer ${who}`, 'content-type': 'application/json' }, body: body && JSON.stringify(body) }); const v = await r.json(); if (!r.ok) throw new Error(`${path}: ${v.error}`); return v; };
  return { url, token, other, up, down, sam: api(token), alex: api(other), end: async () => { await down(); rmSync(data, { recursive: true, force: true }); } };
}
