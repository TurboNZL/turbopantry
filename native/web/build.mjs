// Puts the try-out into one page: dist/turbopantry-web.html. Needs cargo, wasm-bindgen 0.2.131 and `npm install` in page/.
//   node build.mjs
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const here = fileURLToPath(new URL('.', import.meta.url)), need = createRequire(`${here}page/package.json`);
const run = (cmd, ...a) => execFileSync(cmd, a, { cwd: here, stdio: 'inherit' });
run('cargo', 'build', '--release', '--target', 'wasm32-unknown-unknown');
run('wasm-bindgen', '--target', 'web', '--no-typescript', '--out-dir', 'pkg', 'target/wasm32-unknown-unknown/release/pantry_web.wasm');
const pack = (p) => gzipSync(readFileSync(p), { level: 9 }).toString('base64');
const shim = (f) => `${here}page/shim/${f}`;
const { outputFiles } = await need('esbuild').build({
  entryPoints: [`${here}page/main.ts`], bundle: true, format: 'iife', minify: true, write: false, target: 'es2022', nodePaths: [`${here}page/node_modules`],
  inject: [`${here}page/shim/globals.ts`],
  define: { WASM: JSON.stringify({ core: pack(`${here}pkg/pantry_web_bg.wasm`), sql: pack(need.resolve('sql.js/dist/sql-wasm.wasm')) }), 'import.meta.url': '"about:blank"' },
  alias: { playwright: shim('node.ts'), 'playwright-core': shim('node.ts'), '@turbopantry/shared': `${here}../../packages/shared/src/index.ts`, 'node:http': shim('http.ts'), 'node:sqlite': shim('sqlite.ts'), ...Object.fromEntries(['crypto', 'fs', 'path', 'child_process', 'url', 'dns', 'dns/promises', 'net', 'https', 'zlib', 'http2', 'tls', 'os', 'stream', 'events', 'util'].map((m) => [`node:${m}`, shim('node.ts')])) },
  external: ['fs', 'path', 'crypto'],
});
const js = outputFiles[0].text.replace(/<\/(script)/gi, '<\\/$1');
mkdirSync(`${here}dist`, { recursive: true });
writeFileSync(`${here}dist/turbopantry-web.html`, `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><title>TurboPantry web try-out</title>
<meta name="claude:search" content="TurboPantry in a browser: a shopping list, recipes with timers and a kitchen that guesses what is left, filled with made-up food. Tap through it; reloading starts over. Dark, glassy look.">
<style>html,body{margin:0;height:100%;overflow:hidden;background:#0d0b14;color:#e8e6f0;font:16px system-ui,sans-serif}#note{position:fixed;inset:0;display:grid;place-content:center;text-align:center;padding:24px}canvas{touch-action:none}</style></head>
<body><div id="note">Starting TurboPantry with made-up food…</div><script>${js}</script></body></html>
`);
console.log(`dist/turbopantry-web.html`);
