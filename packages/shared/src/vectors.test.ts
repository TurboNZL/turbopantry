// Questions and answers for the Rust core (native/core): what THIS code says, written down in a form any language can read. Each file in native/vectors is a list of
// [function, arguments, answer]. The Rust has to give the same answers (`cargo test` in native/). After a deliberate change to a rule here:
// UPDATE_VECTORS=1 pnpm --filter @turbopantry/shared test, then make the Rust agree.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from 'vitest';
import * as S from './index.ts';
import type { Ingredient, Item } from './index.ts';

type Fn = (...a: never[]) => unknown;
class Book {
  rows: [string, unknown[], unknown][] = [];
  ask(name: string, fn: Fn, ...args: unknown[]) { this.rows.push([name, args.map((a) => (a === undefined ? null : a)), (fn as (...a: unknown[]) => unknown)(...args) ?? null]); }
  check(file: string) {
    const path = fileURLToPath(new URL(`../../../native/vectors/${file}.json`, import.meta.url));
    const text = `[\n${this.rows.map((r) => JSON.stringify(r)).join(',\n')}\n]\n`;
    if (process.env.UPDATE_VECTORS) writeFileSync(path, text);
    expect(existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : null).toEqual(JSON.parse(text));
  }
}
/** The same "random" numbers every time. */
function dice(seed: number) { let s = seed; const next = () => { s = (s * 1103515245 + 12345) % 2147483648; return s / 2147483648; }; return { next, of: <T,>(a: readonly T[]): T => a[Math.floor(next() * a.length)]!, one: (p: number) => next() < p }; }

const LINES = [
  '1 1/2 cups all-purpose flour, sifted', '1 (14 oz) can chopped tomatoes', '2-3 tbsp olive oil', '2 – 3 tbsp olive oil', '2 to 3 cloves garlic, crushed', '½ cup milk', '1½ cups sugar', '1 ½ cups sugar', '2.5 kg beef', '2,5 kg beef', '1/4 tsp salt',
  'Salt and pepper to taste', 'a pinch of salt', 'pinch of salt', 'one cup milk', 'two eggs', 'half a cup of cream', 'a half cup cream', 'one half cup cream', 'a quarter cup of milk', 'one third of a cup sugar', 'a dozen eggs', 'dozen eggs', '1⁄2 cup rice', '1 / 2 cup rice', '.5 cup rice', '1/2-cup rice', '3-inch piece ginger',
  'Pkt Coles Ramen Noodles', 'Packet of rice', 'tin of tomatoes', 'can', 'Head of lettuce', 'Bunch coriander', 'canned beans', '2 x Free Range Eggs', '2 × eggs', '2x eggs', '18.2g/1 tbs olive oil', '40g (1/2 cup) grated cheese', '3 1/2 x 350g potato mash', '100 g / 1 cup of spinach', '2 x 400g tins of tomatoes', '2 x 400 g',
  'boneless, skinless, chicken breast', '500g boneless, skinless chicken breast', '2 large, ripe tomatoes', 'large eggs, beaten', 'finely chopped, parsley', '1 onion, finely chopped (optional)', '1 cup pasta of your choice', '200g cheese of choice', '1 fl oz lemon juice', '2 fl. oz. rum', '3 fluid ounces', '1 fl lemon', '8 oz. cream cheese', '2 lbs. potatoes', '6 cans of beans',
  '1 bunch of parsley', '10 g butter (melted) (unsalted)', '()', '( )', '', '   ', '7up', '1', '1/0 cup x', '100', '2 leaves', '3 loaves bread', '1 box', '1 l water', '2 L water', '500ML water', '1 Tbsp. honey', '2 T sugar', '1 c. flour', '2 pk noodles', '5 stalks celery', '1 purée', '250 ml crème fraîche', '1\u00a0cup\u00a0milk', '  2   cups   flour  ',
  '4 chicken thighs, skin on, bone in', ', chopped', 'chopped,', 'extra virgin olive oil', '1 to 2', '1-2 eggs', '1 -2 eggs', '2 to tango', '12 - 14 prawns', '1 cup / 250 ml milk', '250 ml / 1 cup milk', '250ml (1 cup) milk', '1.5l stock', '1 tablespoons butter', '2 Boxes pasta', '2 dashes bitters', '3 pinches salt', '1 handful of basil', 'five spice powder', 'ten',
];
const BLOCKS = ['For the sauce:\n2 cups milk\n1 egg\n\n# Topping\n100 g cheese', 'Seasonings (1 tsp each): paprika, garlic powder, salt', '1 tsp each: paprika and cumin & salt', '2 tbsp each of: oil; vinegar.', '1 tsp each salt', 'Step 2:\nfoo', '#\n1 egg', '# For it:\r\n1 egg\r\n', 'Dressing: \n1 lemon', '1 cup each - rice, beans', 'sauce of 12:\n1 egg'];
const QTY = ['', '1 ', '2 ', '3', '0.5 ', '1/2 ', '1 1/2 ', '2½ ', '¾ ', '250', '1000 ', '1.25 ', '2-4 ', '1½–2 ', '10 to 12 ', 'one ', 'half a ', '3 x ', '1/3 '];
const UNITS = ['', 'cup ', 'cups ', 'g ', 'kg ', 'ml ', 'l ', 'tbsp ', 'tsp ', 'oz ', 'lb ', 'pint ', 'cloves ', 'cans ', 'tin of ', 'packets ', 'bunch ', 'fl oz ', 'slices of ', 'cups of ', '(400 g) tin ', 'handfuls '];
const NAMES = ['flour', 'plain flour', 'caster sugar', 'brown sugar', 'butter', 'rolled oats', 'milk', 'Coles Australian Free Range Eggs', 'fresh fettuccine pasta', 'garlic', 'red onions', 'grated parmesan cheese', 'chicken thigh fillets', 'olive oil', 'tomatoes', 'chilli flakes', 'coconut milk', 'potatoes', 'cherry tomatoes', 'spring onions', 'beef mince', 'avocado oil', 'chicken stock', 'Parmigiano-Reggiano', "baker's flour", 'berries', 'radishes', 'purée', 'BBQ sauce', 'long grain rice'];
const NOTES = ['', '', '', ', chopped', ', finely sliced', ' (optional)', ', at room temperature (soft)', ' to taste', ', peeled, cut in half'];

const item = (id: number, name: string, more: Partial<Item> = {}): Item => ({ id, name, aliases: [], category: S.guessCategory(name), unit: null, qty: 0, step: 1, defaultQty: 1, minQty: 0, mode: 'amount', tracked: true, gramsPerCup: null, place: null, essential: false, ...more });
const ITEMS: Item[] = [
  item(1, 'Eggs', { qty: 6, aliases: ['Coles Australian Free Range Eggs'] }), item(2, 'Plain flour', { unit: 'g', qty: 750, step: 500, defaultQty: 500, mode: 'weight', minQty: 100 }), item(3, 'Fettuccine pasta', { unit: 'g', qty: 100 }), item(4, 'Penne', { unit: 'packet', qty: 2 }), item(5, 'Milk', { unit: 'l', qty: 0.4, minQty: 1, aliases: ['Full cream milk', 'blue top'] }),
  item(6, 'Butter', { unit: 'g', qty: 0 }), item(7, 'Chicken breast', { unit: 'g', qty: 1500, step: 500, mode: 'chunks' }), item(8, 'Chicken thighs', { unit: 'g', tracked: false }), item(9, 'Olive oil', { unit: 'bottle', qty: 1 }), item(10, 'Yoghurt', { qty: 3 }), item(11, 'yogurt', { qty: 0 }), item(12, 'Tomato', { qty: 4 }), item(13, 'Tomatoe paste', {}), item(14, 'Tomato paste', { unit: 'jar', qty: 1 }),
  item(15, 'Garlic', { unit: 'clove', qty: 5 }), item(16, 'Parmesan', { unit: 'g', qty: 80, gramsPerCup: 100 }), item(17, 'Parmesan cheese', { unit: 'g', qty: 0 }), item(18, 'crème fraîche', { unit: 'ml', qty: 200 }), item(19, 'the', {}), item(20, 'Chilli', { qty: 2 }), item(21, 'Chicken stock', { unit: 'ml', qty: 1000 }), item(22, 'Élan bars', { unit: 'box', qty: 1 }), item(23, 'BBQ Sauce', {}), item(24, 'bbq sauce hot', {}),
];
const STEPS = [
  'Melt the butter in a pan, add 175g bacon and 2 cloves garlic. Cook for 4 minutes at 180°C.', 'Add 1/2 cup of milk and 2 x eggs, then 1 1/2 tsp of olive oil.', 'Simmer for 1 hour 30 minutes, stirring every 10-15 min.', 'Rest 1½ hours or 45 seconds, about 5 g of flour, 2 tablespoons sugar.', 'Beat about 3 large eggs with ½ cup plain flour (250 g flour if weighing).', 'Bake 20 minutes', 'Bake for 20 – 25 minutes, then 1/2 hour more; 1 1/2 hours in all.', 'Nothing here.', '',
  'Whisk the Fettuccine   pasta with tomatoes, Tomatoes and TOMATO.', 'Add 2–3 cups flour and 1 kg potatoes', 'Leave 2 days, then 100 hours, then 0 min, 1 h and 2 hrs and 5 mins.', '12minutes; 3,5 hours; 90 secs', 'Mix baker’s flour, "baker\'s flour" and the pasta-water', 'Add 100\u00a0g butter and 1 cup (250ml) milk', 'half an hour, one hour, 2 hours and 5 minutes',
];
const RECIPE: Ingredient[] = ['100g butter', '2 cloves garlic', '175 g shortcut bacon rashers', '1/2 cup milk', '3 large eggs', '1 cup plain flour', '1 tsp olive oil', '500 g fresh fettuccine pasta', '4 ripe tomatoes', "2 cups baker's flour", '1 kg potatoes', '1 cup sugar', '1 tsp salt'].map((l) => S.parseIngredient(l));
const FACTORS = [1, 2, 0.5, 1.5, 1 / 3];

function lines(): string[] { const d = dice(7), out = [...LINES]; for (let i = 0; i < 1200; i++) out.push(`${d.of(QTY)}${d.of(UNITS)}${d.of(NAMES)}${d.of(NOTES)}`); return [...new Set(out)]; }

test('amounts', () => {
  const b = new Book(), all = lines(), parsed = all.map((l) => S.parseIngredient(l));
  for (const l of all) b.ask('parseIngredient', S.parseIngredient, l, null);
  b.ask('parseIngredient', S.parseIngredient, '1 egg', 'Cake');
  for (const l of LINES) { b.ask('splitAmount', S.splitAmount, l); b.ask('normaliseQuantityText', S.normaliseQuantityText, l); b.ask('sectionHeading', S.sectionHeading, l); }
  for (const t of BLOCKS) { b.ask('parseIngredientBlock', S.parseIngredientBlock, t); b.ask('ingredientsToBlock', S.ingredientsToBlock, S.parseIngredientBlock(t)); }
  for (const t of ['1 1/2', '½', '1½', '2.5', '1/4', '1/0', 'x', '', '1 x', '3,5', '1 2 3', '⅞', '2 ⅔']) b.ask('parseQuantity', S.parseQuantity, t);
  for (const w of ['Cups', 'c', 'boxes', 'Tbsp.', 'glasses', 's', 'es', 'lbs', 'pinches', 'dashes', 'bunches', 'litres', 'T']) b.ask('canonicalUnit', S.canonicalUnit, w);
  const numbers = [0, 0.01, 0.02, 0.125, 0.2, 0.25, 0.33, 1 / 3, 0.5, 0.6, 0.66, 0.99, 1, 1.004, 1.1, 1.5, 1.98, 2, 2.37, 2.45, 2.75, 10.05, 99.95, 100, 453.592, 1000, 1234.5, 0.05, 1e7];
  for (const n of numbers) { b.ask('formatQuantity', S.formatQuantity, n); b.ask('roundNice', S.roundNice, n); for (const u of [null, 'g', 'kg', 'l', 'ml', 'cup', 'box', 'clove', 'odd']) b.ask('formatStock', S.formatStock, n, u); for (const u of ['g', 'kg', 'l', 'ml', 'can']) b.ask('prettyStock', S.prettyStock, n, u); }
  const units = [null, 'mg', 'g', 'kg', 'oz', 'lb', 'ml', 'l', 'tsp', 'tbsp', 'cup', 'fl oz', 'pint', 'quart', 'gallon', 'can', 'clove'];
  for (const u of units) { b.ask('dimensionOf', S.dimensionOf, u); for (const v of units) for (const g of [null, 125]) b.ask('convertAmount', S.convertAmount, 1.5, u, v, g); }
  for (const n of NAMES) for (const o of [null, 0, 110]) b.ask('gramsPerCupFor', S.gramsPerCupFor, n, o);
  parsed.forEach((i, k) => { if (k < 110 || k % 4 === 0) for (const mode of ['original', 'metric-cups', 'metric-grams'] as const) b.ask('displayAmount', S.displayAmount, i, FACTORS[k % FACTORS.length], mode, k % 7 === 0 ? 100 : null); });
  b.ask('unscalableLines', S.unscalableLines, parsed.slice(0, 130)); b.ask('unscalableLines', S.unscalableLines, ['one cup', '1/0 cups flour', 'a tsp', 'a teaspoonful', '½', 'half litre'].map((raw) => ({ raw, quantity: null, quantityMax: null, unit: null, name: raw, note: null, section: null })));
  b.check('amounts');
});

test('method', () => {
  const b = new Book(), names = RECIPE.map((i) => i.name); // only the names count, so only they are written down
  const highlight = (step: string, of: string[], opts: { hideQuantities?: boolean; factor?: number }) => S.highlightStep(step, of.map((name) => ({ raw: name, quantity: null, quantityMax: null, unit: null, name, note: null, section: null })), opts);
  for (const s of STEPS) {
    b.ask('findTimes', S.findTimes, s);
    for (const o of [{}, { hideQuantities: true }, { factor: 2 }, { factor: 0.5 }, { factor: 1.5, hideQuantities: true }]) b.ask('highlightStep', highlight, s, names, o);
    b.ask('highlightStep', highlight, s, [], {});
  }
  for (const n of [...NAMES, 'a', 'of the', 'eggs (large)', 'can', 'extra', 'ripe', '2 eggs', 'x-large eggs']) b.ask('nameVariants', S.nameVariants, n);
  for (const t of ['1/2 cup ', '175g ', '2 x ', '2 cloves of ', '1 1/2 tsp of ', 'about 3 ', '2–3 cups ', '100 g', '1l ', '3 ', '1.5kg of ']) for (const f of FACTORS) b.ask('scaleAmountText', S.scaleAmountText, t, f);
  b.ask('cleanSteps', S.cleanSteps, ['1', '2.', 'Step 3', ' step 4: ', 'Directions', 'Method:', '1. Mix', '2) Bake', 'Step 5. Rest', '3 eggs go in', '10.Go', '', 'Instructions', 'Preparation of it']);
  const d = dice(3);
  for (let i = 0; i < 250; i++) { const s = `Add ${d.of(QTY)}${d.of(UNITS)}${d.of(['butter', 'garlic', 'bacon', 'milk', 'eggs', 'plain flour', 'pasta', 'tomatoes', 'salt'])} and ${d.of(['cook', 'wait', 'bake'])} ${d.of(['', 'for '])}${d.of(QTY)}${d.of(['minutes', 'min', 'hours', 'hr', 'seconds', 'cups milk', ' minutes'])}.`; b.ask('highlightStep', highlight, s, names, d.one(0.3) ? { hideQuantities: true } : { factor: d.of(FACTORS) }); b.ask('findTimes', S.findTimes, s); }
  b.check('method');
});

test('items', () => {
  const b = new Book();
  b.ask('GROUP_SECTIONS', () => S.GROUP_SECTIONS); b.ask('PLACES', () => S.PLACES); b.ask('COUNT_MODE_LABELS', () => S.COUNT_MODE_LABELS);
  const names = [...new Set([...NAMES, ...ITEMS.map((i) => i.name), ...LINES, 'frozen peas', 'ice cream', 'toilet paper', 'dog food', 'nappies', 'chicken', 'cream cheese', 'peanut butter', 'coconut cream', 'baking powder', 'red pepper', 'black pepper', 'bus', 'bliss', 'asparagus', 'knives', 'boxes', 'dishes', 'glass', 'pies', 'shoes', 'UHT milk', 'a la carte', 'half-and-half', 'fish/chips', 'EGGS of the day', '(large) eggs', 'élan', 'nuts & seeds', 'tea, green.'])];
  for (const n of names) { b.ask('titleCase', S.titleCase, n); b.ask('nameTokens', S.nameTokens, n); b.ask('itemKey', S.itemKey, n); b.ask('cleanItemName', S.cleanItemName, n); b.ask('guessCategory', S.guessCategory, n); }
  for (const n of [...NAMES, 'pasta', 'chicken', 'tomato paste', 'cheese', 'coles egg', 'blue top milk', 'the', '', 'cream', 'thigh chicken', 'low fat yoghurt']) { const m = S.matchItems(n, ITEMS); b.rows.push(['matchItems', [n, ITEMS.map((i) => i.id)], { exact: m.exact?.id ?? null, candidates: m.candidates.map((c) => [c.item.id, c.kind]) }]); }
  for (const q of ['ch', 'chick bre', 'c', 'milk', 'blue', 'to', 'tom pa', 'x', '', 'pasta', 'e', 'free range', 'él', 'bbq', 'yo', '-']) for (const n of [3, 8]) b.rows.push(['searchItems', [q, n], S.searchItems(ITEMS, q, n).map((i) => i.id)]);
  for (const gone of [[], ['16:17', '10:11']]) b.rows.push(['findDuplicates', [gone], S.findDuplicates(ITEMS, new Set(gone)).map((p) => [p.a.id, p.b.id, p.reason])]);
  for (const o of [null, [], ['Eggs', 'Nope', 'Fruit']]) b.ask('groupOrder', (x: string[] | null) => S.groupOrder(x ? { order: x } : null), o);
  for (const t of ['750 ch', '750 g ch', '750 grams ch', 'milk', '2kg flour', '7up', '3 eggs', '½ cup rice', '1.5 l milk', '2', '', '  6 eggs ', '2 x eggs', '1/2 kg mince', 'one egg', '10g']) b.ask('parseQuickAdd', S.parseQuickAdd, t);
  for (const u of [null, 'g', 'kg', 'ml', 'l', 'cup', 'can']) { b.ask('fineStep', S.fineStep, u); for (const m of [null, ...S.COUNT_MODES]) b.ask('defaultsForUnit', (x: string | null, y: S.CountMode | null) => S.defaultsForUnit(x, y ?? undefined), u, m); }
  const words = ['Eggs', 'eggs', 'Élan', 'elan', 'egg', 'Zoo', 'apple', 'Apple pie', 'apple-pie', '7up', '12 eggs', 'crème', 'creme', 'cremes', '(x)', 'a b', 'ab', "a'b", 'BBQ', 'bbq sauce'];
  b.rows.push(['sorted', [words], [...words].sort((x, y) => x.localeCompare(y))]);
  for (const l of lines().filter((_, k) => k < 110 || k % 6 === 0)) b.ask('suggestItemUnit', S.suggestItemUnit, S.parseIngredient(l));
  writeFixture(); b.check('items');
});
/** The pantry the other files ask about. */
function writeFixture() { const b = new Book(); b.ask('pantry', () => ITEMS); b.check('pantry'); }

test('stock', () => {
  const b = new Book(), d = dice(11);
  for (const it of ITEMS) b.ask('plentyInStock', S.plentyInStock, it);
  const ings = ['2 eggs', '1 cup flour', '250 g plain flour', '1-2 cups milk', 'milk', '3 cloves garlic', '1 lb chicken breast', '2 tbsp olive oil', '1 cup grated parmesan', '100 g butter', 'butter', '1 kg flour'].map((l) => S.parseIngredient(l));
  for (const i of ings) for (const it of [null, ...ITEMS.slice(0, 9), ITEMS[14]!, ITEMS[15]!]) b.ask('stockStatus', S.stockStatus, i, d.of(FACTORS), it);
  b.check('stock');
});
