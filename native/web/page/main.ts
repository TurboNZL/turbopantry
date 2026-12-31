// The page: starts the server in memory and the core, and does for the core what only a host can.
import initSqlJs from 'sql.js';
import init, { ask, start, tell } from '../pkg/pantry_web.js';
import { sample } from './sample.ts';
import { startServer } from './server.ts';

declare const WASM: { core: string; sql: string };
const unpack = async (b64: string) => new Response(new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
const note = document.getElementById('note')!;

async function run() {
  const g = globalThis as any;
  g.SQL = await initSqlJs({ wasmBinary: await unpack(WASM.sql) });
  const server = startServer(); await sample(server.api);
  const kept: Record<string, unknown> = { server: { url: 'http://pantry.invalid', token: server.token }, user: 'Sam' };
  let queue = Promise.resolve();
  g.pantryOffset = () => -new Date().getTimezoneOffset();
  g.pantryDeed = (json: string) => {
    const d = JSON.parse(json);
    // answers come later, in the order asked: the core is never called while it is still talking
    if (d.do === 'request') queue = queue.then(async () => { const u = new URL(d.url); const r = await server.call(d.method, u.pathname + u.search, d.headers, d.body); ask('answer', JSON.stringify({ id: d.id, status: r.status, body: r.body })); }).catch((e) => console.error(e));
    else if (d.do === 'keep') { if (d.value === null) delete kept[d.key]; else kept[d.key] = d.value; }
    else if (d.do === 'open') window.open(d.url, '_blank', 'noopener');
    else if (d.do === 'scan' || d.do === 'photo' || d.do === 'file') queueMicrotask(() => tell('Not in this try-out: that needs a phone.'));
  };
  await init({ module_or_path: await unpack(WASM.core) });
  start(JSON.stringify(kept));
  note.remove();
}
run().catch((e) => { note.textContent = `This did not start: ${e?.message ?? e}. It needs a browser with WebGL 2.`; });
