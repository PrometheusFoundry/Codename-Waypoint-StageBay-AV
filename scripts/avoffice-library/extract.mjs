// Extract the specs-only device catalogue from the author's own AV OFFICE install.
//
//   npm i acorn acorn-walk        (in an empty folder outside the repo)
//   node extract.mjs "<AV OFFICE>/resources/app/out/renderer/assets/index-*.js" out.json
//
// Statically parses the bundle, keeps only the top-level statements that the device list
// (`Fi`) and the card list (`He`) depend on, runs them in a bare VM with no DOM, and writes
// ids, names, ports, slots and cards. Positions, colours and drawing hints are dropped.
// The bundle itself is never committed. Names are minified and change per build: check the
// two seed names below against the bundle before trusting a new build.
import fs from 'fs';
import vm from 'vm';
import * as acorn from 'acorn';
import * as walk from 'acorn-walk';

const [, , bundle, outFile, devSeed = 'Fi', cardSeed = 'He'] = process.argv;
const src = fs.readFileSync(bundle, 'utf8');
const ast = acorn.parse(src, { ecmaVersion: 'latest', sourceType: 'module' });
const decl = new Map();
ast.body.forEach((st, i) => {
  const names = [];
  if (st.type === 'VariableDeclaration')
    st.declarations.forEach((d) => walk.simple(d.id, { Identifier: (n) => names.push(n.name) }));
  else if (st.type === 'FunctionDeclaration' || st.type === 'ClassDeclaration') names.push(st.id.name);
  names.forEach((n) => decl.set(n, [...(decl.get(n) || []), i]));
});
const idsOf = (st) => { const s = new Set(); walk.full(st, (n) => n.type === 'Identifier' && s.add(n.name)); return s; };
const declares = (st, name) => st.type === 'VariableDeclaration' && st.declarations.some((d) => d.id.name === name);
const need = new Set();
const q = [];
ast.body.forEach((st, i) => {
  if (declares(st, devSeed) || declares(st, cardSeed)) q.push(i);
  if (src.slice(st.start, st.start + cardSeed.length + 6) === `${cardSeed}.push(`) q.push(i); // extra card tables
});
while (q.length) {
  const i = q.pop();
  if (need.has(i)) continue;
  need.add(i);
  for (const id of idsOf(ast.body[i])) for (const j of decl.get(id) || []) if (!need.has(j)) q.push(j);
}
const code = [...need].sort((a, b) => a - b).map((i) => src.slice(ast.body[i].start, ast.body[i].end)).join('\n');
const ctx = vm.createContext({});
vm.runInContext(`${code}\nglobalThis.__D=${devSeed};globalThis.__C=${cardSeed};`, ctx);
const dev = ctx.__D, cards = ctx.__C;

const port = (p) => {
  const o = { id: p.id, label: p.label, type: p.type, dir: p.dir };
  for (const k of ['side', 'slot', 'tag']) if (p[k]) o[k] = p[k];
  if (p.ip) o.ip = true;
  if (p.front) o.front = true;
  return o;
};
const device = (d) => {
  const o = { id: d.id, brand: d.brand, name: d.name, model: d.model, category: d.category, department: d.department, description: d.description || '', rack_units: d.rackUnits ?? 0 };
  if (d.rackWidth) o.rack_width = d.rackWidth;
  if (d.weightKg) o.weight_kg = d.weightKg;
  if (d.variant) o.variant = d.variant;
  if (d.fiber) o.fiber = d.fiber;
  if (d.portsToVerify) o.ports_to_verify = true;
  if (d.led) o.led = d.led;
  if (d.lenses) o.lenses = d.lenses.map((l) => ({ id: l.id, name: l.name, ...(l.note ? { note: l.note } : {}) }));
  if (d.installed) o.installed = d.installed;
  if (d.slots) o.slots = d.slots.map((s) => ({ id: s.id, label: s.label, accepts: s.accepts, default: s.default || '', ...(s.only ? { only: s.only } : {}), ...(s.fam ? { fam: s.fam } : {}) }));
  o.ports = d.ports.map(port);
  return o;
};
const card = (c) => ({ id: c.id, name: c.name, short: c.short, kind: c.kind, fam: c.fam || 'em', ports: c.rows.flat().map((p) => ({ id: p.id, label: p.label, type: p.type, tag: p.tag })) });
const devices = dev.map(device).sort((a, b) => (a.id < b.id ? -1 : 1));
const cs = cards.map(card).sort((a, b) => (a.id < b.id ? -1 : 1));
const lines = ['{', '"devices":[', devices.map((d) => JSON.stringify(d)).join(',\n'), '],', '"cards":[', cs.map((c) => JSON.stringify(c)).join(',\n'), ']', '}'];
fs.writeFileSync(outFile, lines.join('\n') + '\n');
console.error(`${devices.length} devices, ${cs.length} cards`);
