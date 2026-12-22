// OSC address matching for cue messages (stage 2a of docs/stage2-show-control.md). Pure: no DOM, no engine.
//   /cue/<number>/...      one cue by number, or every cue whose number matches a pattern
//   /cue/playhead/...      the standby cue
//   /cue_id/<id>/...       one cue by its permanent id
// Patterns follow OSC 1.0: ? (one character), * (any run), [abc] [a-c] [!abc] (one character from a set), {one,two} (alternatives).
(function () {
  const M = window.Model;
  const HAS_PATTERN = /[?*[\]{}]/;

  // OSC pattern -> RegExp (anchored). An unclosed [ or { is plain text.
  function toRegExp(p) {
    let out = '';
    for (let i = 0; i < p.length; i++) {
      const ch = p[i];
      if (ch === '?') out += '.';
      else if (ch === '*') out += '.*';
      else if (ch === '[') {
        const j = p.indexOf(']', i + 2);
        if (j < 0) { out += '\\['; continue; }
        let set = p.slice(i + 1, j), neg = '';
        if (set[0] === '!') { neg = '^'; set = set.slice(1); }
        out += '[' + neg + set.replace(/[\\\]^]/g, '\\$&') + ']'; i = j;
      } else if (ch === '{') {
        const j = p.indexOf('}', i + 1);
        if (j < 0) { out += '\\{'; continue; }
        out += '(?:' + p.slice(i + 1, j).split(',').map(s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|') + ')'; i = j;
      } else out += ch.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    }
    try { return new RegExp('^' + out + '$'); } catch { return null; }
  }
  const matches = (pattern, text) => { const r = toRegExp(pattern); return !!r && r.test(String(text)); };

  // The cues an address part names. ctx: { cues (the show tree), playhead (cue id or null) }. 'kind' is 'number' | 'playhead' | 'id'.
  function resolve(kind, value, ctx) {
    const all = M.flatten(ctx.cues, true).map(r => r.cue);
    if (kind === 'playhead') return all.filter(c => c.id === ctx.playhead);
    if (kind === 'id') return all.filter(c => c.id === value);
    if (!HAS_PATTERN.test(value)) return all.filter(c => c.number !== '' && c.number === value);
    const re = toRegExp(value);
    return re ? all.filter(c => c.number !== '' && re.test(c.number)) : [];
  }
  window.OscAddr = { toRegExp, matches, resolve, HAS_PATTERN };
})();
