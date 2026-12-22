// OSC cue properties (stage 2b of docs/stage2-show-control.md): which cue settings a message can read or change, and how a value is
// checked. Pure. A write that does not pass its check changes nothing.
(function () {
  const M = window.Model;
  const num = (v) => { const n = typeof v === 'number' ? v : parseFloat(v); return Number.isFinite(n) ? n : null; };
  const bool = (v) => (v === true || v === 1 || /^(1|true|yes|on)$/i.test(String(v))) ? true : (v === false || v === 0 || /^(0|false|no|off)$/i.test(String(v))) ? false : null;
  const text = (max) => (v) => (typeof v === 'string' && v.length <= max) ? v : null;
  const secs = (v) => { const n = num(v); return n != null && n >= 0 && n <= 86400 ? n : null; };
  // check(value) returns the value to store, or null when it is not acceptable.
  const PROPS = {
    name: { key: 'name', check: text(200) },
    notes: { key: 'notes', check: text(4000) },
    // The number is how a cue is addressed, so it may not hold characters that break or pattern-match an OSC address.
    number: { key: 'number', check: (v) => (typeof v === 'string' && v.length <= 40 && !/[\s/?*[\]{}#,]/.test(v)) ? v : (typeof v === 'number' ? String(v) : null) },
    armed: { key: 'armed', check: bool },
    preWait: { key: 'preWait', check: secs },
    postWait: { key: 'postWait', check: secs },
    continueMode: { key: 'continueMode', check: (v) => ['none', 'auto-continue', 'auto-follow'].includes(v) ? v : null },
    colorName: { key: 'color', check: (v) => { const s = String(v).toLowerCase(); return s === 'none' ? '' : Object.hasOwn(M.COLORS, s) ? s : null; }, read: (c) => c.color || 'none' },
  };
  const has = (name) => Object.hasOwn(PROPS, name);
  const read = (cue, name) => { const p = PROPS[name]; return p.read ? p.read(cue) : cue[p.key]; };
  // -> { props: { field: value } } or { error: 'text' }
  function write(name, value) {
    const p = PROPS[name], v = p.check(value);
    return v === null ? { error: `bad value for ${name}` } : { props: { [p.key]: v } };
  }
  window.OscProps = { has, read, write, names: () => Object.keys(PROPS) };
})();
