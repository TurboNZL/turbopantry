import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { readListPdf } from '../src/import/list-pdf.ts';

// Made-up food, printed to PDF by a browser the way the other app prints its list.
const list = () => readListPdf(readFileSync(new URL('./fixtures/list.pdf', import.meta.url)));

describe('a list from a PDF', () => {
  it('reads names, headings, amounts, notes and what is crossed off', async () => {
    const { title, things } = await list();
    expect(title).toBe('Weekly shop');
    const of = (name: string) => things.find((t) => t.name === name)!;
    expect(of('Cheese (the tasty one)')).toEqual({ name: 'Cheese (the tasty one)', heading: 'Dairy', qty: null, unit: null, note: '', crossed: false });
    expect(of('Milk')).toMatchObject({ qty: 3, unit: null });
    expect(of('carrots')).toMatchObject({ heading: 'Produce', note: 'Specifically the fine loose ones (not bagged)', crossed: false });
    expect(of('Onion rings')).toMatchObject({ qty: 67, crossed: true });
    expect(of('Oranges')).toMatchObject({ qty: 2, unit: 'kg', crossed: false });
    expect(of('Clangle')).toMatchObject({ heading: 'Other', crossed: true });
    expect(of('Plantains').crossed).toBe(false);
    expect(of('Bagels')).toMatchObject({ heading: 'Bakery', note: 'Sesame', crossed: true });
  });
  it('keeps every line over the pages', async () => {
    const { things } = await list();
    const many = things.filter((t) => t.name.startsWith('Thing '));
    expect(many.map((t) => t.name)).toEqual(Array.from({ length: 45 }, (_, i) => `Thing ${i + 1}`));
    expect(many.map((t) => t.crossed)).toEqual(Array.from({ length: 45 }, (_, i) => i % 2 === 0));
    expect(things).toHaveLength(53);
  });
});
