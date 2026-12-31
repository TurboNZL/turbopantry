/**
 * A shopping list printed to a PDF by another app (AnyList's layout): a title, a bold heading for each part of the shop, "• name (amount)" lines, a note in
 * another face under a line, and a thin line through what is crossed off. Text and lines are read as they are in the file; nothing is guessed from a picture.
 */
import { parseQuickAdd } from '@turbopantry/shared';

export interface PdfThing { name: string; heading: string; qty: number | null; unit: string | null; note: string; crossed: boolean }
export interface PdfList { title: string; things: PdfThing[] }

interface Run { text: string; x: number; y: number; w: number; size: number; font: string }
interface Stroke { x0: number; x1: number; y: number }
type Matrix = [number, number, number, number, number, number];

const MOST_PAGES = 40, MOST_THINGS = 1000;
const times = (a: Matrix, b: Matrix): Matrix => [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]];

export async function readListPdf(data: Uint8Array): Promise<PdfList> {
  const pdfjs = await import('pdfjs-dist/legacy/build/pdf.mjs'); // loaded when a list is first brought: it is large
  const loading = pdfjs.getDocument({ data: new Uint8Array(data), verbosity: 0 });
  const doc = await loading.promise;
  const out: PdfList = { title: '', things: [] };
  let headingFont = '', heading = '', last: { thing: PdfThing; font: string } | null = null;
  try {
    for (let n = 1; n <= Math.min(doc.numPages, MOST_PAGES); n++) {
      const page = await doc.getPage(n);
      const runs: Run[] = [];
      for (const i of (await page.getTextContent()).items) if ('str' in i && i.str.trim()) runs.push({ text: i.str, x: i.transform[4], y: i.transform[5], w: i.width, size: Math.abs(i.transform[3]), font: i.fontName });
      const strokes: Stroke[] = [];
      const ops = await page.getOperatorList();
      let at: Matrix = [1, 0, 0, 1, 0, 0]; const before: Matrix[] = [];
      for (let k = 0; k < ops.fnArray.length; k++) {
        const fn = ops.fnArray[k], args = ops.argsArray[k];
        if (fn === pdfjs.OPS.save) before.push(at);
        else if (fn === pdfjs.OPS.restore) at = before.pop() ?? at;
        else if (fn === pdfjs.OPS.transform) at = times(at, args as Matrix);
        else if (fn === pdfjs.OPS.constructPath && args[2]) {
          const [ax, ay, bx, by] = args[2] as ArrayLike<number> & number[];
          const p = (x: number, y: number) => [at[0] * x + at[2] * y + at[4], at[1] * x + at[3] * y + at[5]];
          const [x0, y0] = p(ax!, ay!), [x1, y1] = p(bx!, by!);
          if (Math.abs(y1! - y0!) <= 2 && Math.abs(x1! - x0!) > 3) strokes.push({ x0: Math.min(x0!, x1!), x1: Math.max(x0!, x1!), y: (y0! + y1!) / 2 });
        }
      }
      const lines: Run[][] = [];
      for (const r of runs.sort((a, b) => b.y - a.y || a.x - b.x)) { const line = lines.at(-1); if (line && Math.abs(line[0]!.y - r.y) < 2) line.push(r); else lines.push([r]); }
      for (const line of lines) {
        line.sort((a, b) => a.x - b.x);
        const first = line[0]!;
        // pieces of one word come apart around joined letters ("fi"): a space only where there is room for one
        const words = (rs: Run[]) => rs.map((r, i) => (i && r.x - (rs[i - 1]!.x + rs[i - 1]!.w) > r.size * 0.15 ? ` ${r.text}` : r.text)).join('').normalize('NFKC').replace(/\s+/g, ' ').trim();
        if (first.text.trim().startsWith('•')) {
          const rest = line.map((r, i) => (i ? r : { ...r, text: r.text.replace(/^\s*•\s*/, '') })).filter((r) => r.text.trim());
          if (!rest.length || out.things.length >= MOST_THINGS) continue;
          const size = rest[0]!.size;
          // the amount is set smaller, in brackets; brackets of the same size belong to the name
          const open = rest.findIndex((r, i) => i > 0 && r.size < size - 0.5 && r.text.trim().startsWith('('));
          const name = words(open < 0 ? rest : rest.slice(0, open)), amount = open < 0 ? '' : words(rest.slice(open)).replace(/^\(|\)$/g, '').trim();
          if (!name) continue;
          const crossed = strokes.some((s) => s.y > rest[0]!.y + size * 0.1 && s.y < rest[0]!.y + size * 0.7 && s.x0 < rest[0]!.x + rest[0]!.w * 0.5 && s.x1 > rest[0]!.x + rest[0]!.w * 0.5);
          const thing: PdfThing = { name: name.slice(0, 100), heading, ...howMuch(amount), crossed };
          out.things.push(thing); last = { thing, font: rest[0]!.font };
        } else {
          const text = words(line);
          if (!out.title && !heading && !last) { out.title = text; headingFont = first.font; }
          else if (first.font === headingFont) { heading = text; last = null; }
          else if (last) {
            if (first.font === last.font) last.thing.name = `${last.thing.name} ${text}`.slice(0, 100); // a long name, gone on to the next line
            else last.thing.note = `${last.thing.note} ${text}`.trim().slice(0, 200);
          }
        }
      }
    }
  } finally { await loading.destroy(); }
  return out;
}

/** "3", "2 kg", "500g"; anything else ("a big one") is worth keeping as a note. */
function howMuch(amount: string): { qty: number | null; unit: string | null; note: string } {
  if (!amount) return { qty: null, unit: null, note: '' };
  const p = parseQuickAdd(`${amount} thing`);
  if (p.words === 'thing' && p.qty !== null) return { qty: p.qty > 0 ? p.qty : null, unit: p.qty > 0 ? p.unit : null, note: '' };
  return { qty: null, unit: null, note: amount.slice(0, 200) };
}
