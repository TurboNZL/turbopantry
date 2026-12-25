#!/usr/bin/env node
// Writes the icons the core names (Kinds.kt) and the few the painter adds as Android drawables: lucide's (ISC licence), as in the web client. From TurboKeep's script.
// Usage: node native/android/icons.mjs
import { mkdirSync, readFileSync, writeFileSync, copyFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const lucide = join(root, 'apps/web/node_modules/lucide-react');
const main = join(root, 'native/android/app/src/main');
const own = ['arrow-left', 'minus'];
const kebab = (s) => s.replace(/([A-Z])/g, '-$1').replace(/(\d+)/g, '-$1').toLowerCase();
const names = [...own, .../enum class IconName \{ (.*) \}/.exec(readFileSync(join(main, 'kotlin/app/turbopantry/Kinds.kt'), 'utf8'))[1].replaceAll('`', '').split(', ').map(kebab)];

const n = (v) => Number(v ?? 0);
const paths = {
  path: (a) => a.d,
  circle: ({ cx, cy, r }) => `M${n(cx) - n(r)},${cy}a${r},${r} 0 1,0 ${2 * n(r)},0a${r},${r} 0 1,0 ${-2 * n(r)},0z`,
  line: ({ x1, y1, x2, y2 }) => `M${x1},${y1}L${x2},${y2}`,
  polyline: ({ points }) => { const p = points.trim().split(/[\s,]+/); return 'M' + p.map((v, i) => v + (i % 2 ? (i < p.length - 1 ? 'L' : '') : ',')).join(''); },
  rect: ({ x, y, width: w, height: h, rx }) => { const r = n(rx); return `M${n(x) + r},${n(y)}h${w - 2 * r}a${r},${r} 0 0,1 ${r},${r}v${h - 2 * r}a${r},${r} 0 0,1 ${-r},${r}h${-(w - 2 * r)}a${r},${r} 0 0,1 ${-r},${-r}v${-(h - 2 * r)}a${r},${r} 0 0,1 ${r},${-r}z`; },
};
mkdirSync(join(main, 'res/drawable'), { recursive: true });
for (const name of names) {
  const read = (file) => { const t = readFileSync(join(lucide, `dist/esm/icons/${file}.mjs`), 'utf8'); const to = /\{ default \} from '\.\/(.+)\.mjs'/.exec(t); return to ? read(to[1]) : t; }; // an old name leads to the new one
  const src = read(name);
  const { node: nodes } = new Function(`return ${/const __iconData = (\{[\s\S]*?\n\});/.exec(src)[1]}`)();
  const body = nodes.map(([tag, a]) => `    <path android:pathData="${paths[tag](a)}" android:strokeColor="#FF000000" android:strokeWidth="2" android:strokeLineCap="round" android:strokeLineJoin="round" />`).join('\n');
  writeFileSync(join(main, `res/drawable/ic_l_${name.replaceAll('-', '_')}.xml`), `<!-- lucide "${name}" (ISC), made by native/android/icons.mjs -->\n<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24">\n${body}\n</vector>\n`);
}
copyFileSync(join(lucide, 'LICENSE'), join(main, 'assets/Lucide-LICENSE.txt'));
console.log(`${names.length} icons`);
