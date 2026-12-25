// The web client's own small rules, for the Rust core: see packages/shared/src/vectors.test.ts. After a deliberate change: UPDATE_VECTORS=1 pnpm test.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import { parseIngredient, type Item } from '@turbopantry/shared';
import { defaultChoices } from '../src/components/IngredientLinker.tsx';
import { patchForMode } from '../src/components/ItemSheet.tsx';
import { decodePairCode, encodePairCode } from '../src/lib/pairCode.ts';
import { clock, spoken } from '../src/lib/timers.ts';

const at = (f: string) => fileURLToPath(new URL(`../../../native/vectors/${f}.json`, import.meta.url));
function check(file: string, rows: [string, unknown[], unknown][]) {
  const text = `[\n${rows.map((r) => JSON.stringify(r)).join(',\n')}\n]\n`;
  if (process.env.UPDATE_VECTORS) writeFileSync(at(file), text);
  expect(existsSync(at(file)) ? JSON.parse(readFileSync(at(file), 'utf8')) : null).toEqual(JSON.parse(text));
}
const pantry = () => (JSON.parse(readFileSync(at('pantry'), 'utf8')) as [string, unknown[], Item[]][])[0]![2];

test('links', () => {
  const lines = ['3 eggs', '2 Coles Australian Free Range Eggs', '500 g pasta', '1 cup fettuccine', '2 cups flour', '1 onion, chopped', '1 tbsp tomato paste', '100 g cheese', '200 g chicken', 'salt to taste', '1 packet penne pasta', '2 spring onions', '1 cup coconut milk'];
  const ings = lines.map((l) => parseIngredient(l));
  const linked = [{ ...parseIngredient('1 mystery'), itemId: 5 }, { ...parseIngredient('1 gone'), itemId: 999 }];
  check('links', [['defaultChoices', [ings], defaultChoices(ings, pantry())], ['defaultChoices', [linked], defaultChoices(linked, pantry())]]);
});
test('words', () => {
  const rows: [string, unknown[], unknown][] = [];
  for (const s of [0, 0.2, 1, 45, 59, 60, 61, 90, 150, 600, 1050, 3599, 3600, 3661, 5400, 7200, 86400]) { rows.push(['clock', [s], clock(s)]); rows.push(['spoken', [s], spoken(s)]); }
  for (const u of [null, 'g', 'kg', 'l', 'can']) for (const m of ['amount', 'chunks', 'weight'] as const) rows.push(['patchForMode', [u, m], patchForMode({ unit: u }, m)]);
  const codes = [{ url: 'https://pantry.example.org', token: 'abc' }, { url: 'http://10.0.0.2:47900', token: 'tök€n', access: { id: 'id.access', secret: 'shh' } }, { url: '', token: 't' }].map(encodePairCode);
  codes.forEach((c, i) => rows.push(['encodePairCode', [decodePairCode(c)], codes[i]]));
  for (const c of [...codes, `  ${codes[0]!.slice(0, 9)}\n ${codes[0]!.slice(9)} `, 'TP1-', 'TP1-!!!', 'nope', 'KEEP1-abc', encodePairCode({ url: 'ftp://x', token: 't' }), encodePairCode({ url: 'https://x/', token: '' }), encodePairCode({ url: 'https://x.y///', token: 't' })]) rows.push(['decodePairCode', [c], decodePairCode(c)]);
  check('words', rows);
});
