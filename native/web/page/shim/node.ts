// What else the server imports from Node. There is no disk and no other program here; the sign-in of a throwaway database needs no real hash.
import { Buffer } from 'buffer';
export const createHash = () => { let h = 0xcbf29ce484222325n; const o = { update(d: string | Uint8Array) { for (const b of typeof d === 'string' ? Buffer.from(d) : d) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n); return o; }, digest: () => h.toString(16).padStart(16, '0') }; return o; };
export const randomBytes = (n: number) => { const b = Buffer.from(crypto.getRandomValues(new Uint8Array(n))); return { toString: (as?: BufferEncoding) => as === 'base64url' ? b.toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '') : b.toString(as) }; };
export const timingSafeEqual = (a: Uint8Array, b: Uint8Array) => a.length === b.length && a.every((x, i) => x === b[i]);
const none = () => { throw new Error('not in a browser'); };
export const existsSync = () => false;
export const statSync = none, createReadStream = none, chmodSync = none, mkdirSync = none, renameSync = none, writeFileSync = none, readFileSync = none, rmSync = none, spawn = none, execFileSync = none, fileURLToPath = none, lookup = none, request = none, isIP = none, createBrotliDecompress = none, createGunzip = none, createInflate = none;
export const join = (...p: string[]) => p.join('/'), resolve = join, dirname = (p: string) => p.replace(/\/[^/]*$/, ''), extname = (p: string) => /\.[^./]*$/.exec(p)?.[0] ?? '', normalize = (p: string) => p, sep = '/';
export default {};
