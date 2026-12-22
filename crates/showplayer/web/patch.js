// Lighting patch (stage 9d): named fixtures on top of the plain channel syntax. Pure: no DOM, no network, no clock.
// A fixture is { id, name, protocol: 'sacn'|'artnet', universe, host, address (1..512), attrs: ['Dimmer'] or ['Red','Green','Blue'] }.
// A light cue may then say  "Front Wash=full"  (every channel of that fixture),  "Front Wash.Red=50%"  (one attribute)  or the old  "1=255 2-4=50%".
// Names with spaces go in double quotes: "Front Wash"=full, "Front Wash".Red=50%. Matching ignores case. Needs lights.js (LightChannels) loaded first.
(function () {
  const PROTOCOLS = ['sacn', 'artnet'];
  const uniOk = (p, u) => Number.isInteger(u) && (p === 'artnet' ? u >= 0 && u <= 32767 : u >= 1 && u <= 63999);
  const same = (a, b) => a.protocol === b.protocol && a.universe === b.universe && (a.host || '') === (b.host || '');
  const lc = (s) => String(s || '').trim().toLowerCase();

  // Clean a list from a show file: unknown shapes are dropped or defaulted, nothing is thrown. Always returns a new array.
  function normalize(list) {
    if (!Array.isArray(list)) return [];
    return list.filter(f => f && typeof f === 'object').map((f, i) => ({
      id: typeof f.id === 'string' && f.id ? f.id : 'fx' + (i + 1),
      name: String(f.name == null ? '' : f.name).trim(),
      protocol: f.protocol === 'artnet' ? 'artnet' : 'sacn',
      universe: Math.round(+f.universe) || 0,
      host: String(f.host || '').trim(),
      address: Math.round(+f.address) || 0,
      attrs: (Array.isArray(f.attrs) ? f.attrs : []).map(a => String(a == null ? '' : a).trim()).filter(Boolean).slice(0, 512),
    }));
  }
  const span = (f) => [f.address, f.address + Math.max(1, f.attrs.length) - 1];

  // Problems in a patch: [{ level: 'bad'|'warn', id, text }]. 'bad' = a cue using it will be refused or send to the wrong place.
  function validate(list) {
    const fx = normalize(list), out = [], names = new Map();
    const add = (level, f, text) => out.push({ level, id: f.id, text: `${f.name || '(unnamed)'}: ${text}` });
    for (const f of fx) {
      if (!f.name) add('bad', f, 'has no name');
      else if (/["=,.]/.test(f.name)) add('bad', f, 'the name cannot contain a quote, equals sign, comma or dot');
      else { const k = lc(f.name); if (!names.has(k)) names.set(k, []); names.get(k).push(f); }
      if (!uniOk(f.protocol, f.universe)) add('bad', f, `universe ${f.universe} is out of range for ${f.protocol === 'artnet' ? 'Art-Net (0 to 32767)' : 'sACN (1 to 63999)'}`);
      if (!f.attrs.length) add('bad', f, 'has no channels (give at least one attribute, for example Dimmer)');
      else if (f.attrs.some(a => /["=,.\s]/.test(a))) add('bad', f, 'an attribute name cannot contain spaces, quotes, equals signs, commas or dots');
      else if (new Set(f.attrs.map(lc)).size !== f.attrs.length) add('bad', f, 'two attributes have the same name');
      if (!(f.address >= 1 && span(f)[1] <= 512)) add('bad', f, f.address >= 1 ? `channels ${span(f)[0]}-${span(f)[1]} run past 512` : 'the start address must be 1 to 512');
    }
    for (const list2 of names.values()) if (list2.length > 1) for (const f of list2) add('bad', f, `the name is used ${list2.length} times`);
    for (let i = 0; i < fx.length; i++) for (let j = i + 1; j < fx.length; j++) {
      const a = fx[i], b = fx[j]; if (!same(a, b) || !(a.address >= 1) || !(b.address >= 1)) continue;
      const [a0, a1] = span(a), [b0, b1] = span(b);
      if (a0 <= b1 && b0 <= a1) { add('warn', a, `overlaps "${b.name || '(unnamed)'}" on channels ${Math.max(a0, b0)}-${Math.min(a1, b1)}`); }
    }
    return out;
  }

  // Split "1=255 \"Front Wash\".Red=50%, 4=off" into tokens, keeping quoted names whole. Returns null when a quote is left open.
  function tokens(text) {
    const s = String(text || ''), out = []; let cur = '', q = false;
    for (const ch of s) {
      if (ch === '"') { q = !q; cur += ch; continue; }
      if (!q && /[\s,]/.test(ch)) { if (cur) out.push(cur); cur = ''; continue; }
      cur += ch;
    }
    if (q) return null;
    if (cur) out.push(cur); return out;
  }

  // text: the cue's channel field. patch: the show's fixtures. dflt: { protocol, universe, host } of the cue, used by plain channel numbers.
  // -> { groups: [{ spec, map: {channel: level} }], error }. One group per universe touched; plain numbers go to the cue's own universe.
  function resolve(text, patch, dflt) {
    const LC = window.LightChannels, fx = normalize(patch), toks = tokens(text);
    if (toks === null) return { groups: [], error: 'A quote is not closed' };
    if (!toks.length) return { groups: [], error: 'No channels' };
    const groups = [], grp = (spec) => { let g = groups.find(x => same(x.spec, spec)); if (!g) groups.push(g = { spec: { protocol: spec.protocol, universe: spec.universe, host: spec.host || '' }, map: {} }); return g; };
    for (const t of toks) {
      const eq = t.lastIndexOf('=');
      const target = eq < 0 ? t : t.slice(0, eq);
      if (/^\d/.test(target) || eq < 0) { // plain channels (or junk, which the old parser words the error for)
        const r = LC.parse(t); if (r.error) return { groups: [], error: r.error };
        Object.assign(grp(dflt).map, r.map); continue;
      }
      const m = /^(?:"([^"]*)"|([^".]+))(?:\.(.+))?$/.exec(target);
      if (!m) return { groups: [], error: `"${t}" is not channel=level or "fixture name"=level` };
      const name = m[1] != null ? m[1] : m[2], attr = m[3];
      const f = fx.find(x => lc(x.name) === lc(name));
      if (!f) return { groups: [], error: `No fixture named "${name}" in the patch (Show › Lighting Patch)` };
      if (validate([f]).some(p => p.level === 'bad')) return { groups: [], error: `Fixture "${f.name}" has a problem in the patch (Show › Lighting Patch)` };
      const lv = LC.parse('1=' + t.slice(eq + 1)); if (lv.error) return { groups: [], error: `Level "${t.slice(eq + 1)}" is not 0 to 255, a percent up to 100%, full or off ("${t}")` };
      const level = lv.map[1];
      let idx = f.attrs.map((_, i) => i);
      if (attr != null) { const i = f.attrs.findIndex(a => lc(a) === lc(attr)); if (i < 0) return { groups: [], error: `Fixture "${f.name}" has no "${attr}" (it has ${f.attrs.join(', ')})` }; idx = [i]; }
      const g = grp(f); for (const i of idx) g.map[f.address + i] = level;
    }
    return { groups };
  }

  // Which fixture owns channel `ch` on this universe, and which attribute: { fixture, attr } or null. First match wins when patches overlap.
  function owner(patch, spec, ch) {
    for (const f of normalize(patch)) if (same(f, { protocol: spec.protocol, universe: spec.universe, host: spec.host || '' }) && f.address >= 1 && ch >= f.address && ch < f.address + f.attrs.length) return { fixture: f, attr: f.attrs[ch - f.address] };
    return null;
  }

  window.LightPatch = { PROTOCOLS, normalize, validate, resolve, owner, tokens };
})();
