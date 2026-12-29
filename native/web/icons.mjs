// The app's icon names (native/screens.json) as the painter draws them: Lucide's lines, one string each, from the web app's own lucide-react.
//   node icons.mjs <folder of lucide-react>
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const here = new URL('.', import.meta.url), names = JSON.parse(readFileSync(new URL('../screens.json', here))).icons;
const n = (v) => Number(v ?? 0), at = (v) => +v.toFixed(3);
const path = ([kind, a]) => {
  if (kind === 'path') return a.d;
  if (kind === 'line') return `M${a.x1} ${a.y1}L${a.x2} ${a.y2}`;
  if (kind === 'polyline' || kind === 'polygon') return `M${a.points.trim()}${kind === 'polygon' ? 'z' : ''}`;
  if (kind === 'circle' || kind === 'ellipse') { const rx = n(a.rx ?? a.r), ry = n(a.ry ?? a.r); return `M${at(n(a.cx) - rx)} ${a.cy}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0z`; }
  if (kind === 'rect') { const x = n(a.x), y = n(a.y), w = n(a.width), h = n(a.height), r = n(a.rx ?? a.ry);
    return r ? `M${at(x + r)} ${y}h${at(w - 2 * r)}a${r} ${r} 0 0 1 ${r} ${r}v${at(h - 2 * r)}a${r} ${r} 0 0 1 ${-r} ${r}h${at(2 * r - w)}a${r} ${r} 0 0 1 ${-r} ${-r}v${at(2 * r - h)}a${r} ${r} 0 0 1 ${r} ${-r}z` : `M${x} ${y}h${w}v${h}h${-w}z`; }
  throw new Error(`a ${kind} cannot be drawn`);
};
const kebab = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1-$2').replace(/([a-z])([0-9])/g, '$1-$2').toLowerCase();
const arms = [];
for (const name of names) {
  const { __iconData } = await import(pathToFileURL(`${resolve(process.argv[2])}/dist/esm/icons/${kebab(name)}.mjs`));
  let node = __iconData?.node;
  if (!node) { const other = /from ["']\.\/(.+?)\.mjs["']/.exec(readFileSync(`${process.argv[2]}/dist/esm/icons/${kebab(name)}.mjs`, 'utf8'))[1]; node = (await import(pathToFileURL(`${resolve(process.argv[2])}/dist/esm/icons/${other}.mjs`))).__iconData.node; }
  arms.push(`        "${name[0].toLowerCase()}${name.slice(1)}" => "${node.map(path).join('|')}",`);
}
writeFileSync(new URL('src/icons.rs', here), `//! Made by icons.mjs from Lucide (ISC). The app's icon names, as the painter draws them.\npub fn of(name: &str) -> Option<&'static str> {\n    Some(match name {\n${arms.join('\n')}\n        _ => return None,\n    })\n}\n`);
