// Lighting (stage 9a): channel levels per universe, fades between them, and the frames to send. Pure: time comes in as an argument.
// A light cue sets channels ("1=255 2-4=50% 10=full") on one universe over a fade time. Levels persist after the cue ends, like a lighting desk.
(function () {
  // "1=255 2-4=50% 10=full 11=off" -> { map: { channel: 0..255 }, error }. Separators: spaces or commas. Percent is of 255.
  function parseChannels(text) {
    const map = {}, toks = String(text || '').split(/[\s,]+/).filter(Boolean);
    if (!toks.length) return { map, error: 'No channels' };
    for (const t of toks) {
      const m = /^(\d{1,3})(?:-(\d{1,3}))?=(\d{1,3}%?|full|off)$/i.exec(t);
      if (!m) return { map: {}, error: `"${t}" is not channel=level (for example 1=255, 2-4=50%, 10=full)` };
      const a = +m[1], b = m[2] ? +m[2] : a, v = m[3].toLowerCase();
      if (a < 1 || b > 512 || b < a) return { map: {}, error: `Channels run from 1 to 512 ("${t}")` };
      let lvl = v === 'full' ? 255 : v === 'off' ? 0 : v.endsWith('%') ? Math.round(parseFloat(v) * 255 / 100) : parseInt(v, 10);
      if (!(lvl >= 0 && lvl <= 255) || (v.endsWith('%') && parseFloat(v) > 100)) return { map: {}, error: `Level out of range ("${t}")` };
      for (let c = a; c <= b; c++) map[c] = lvl;
    }
    return { map };
  }
  class Lights {
    constructor() { this.u = new Map(); this.fades = []; this.dirty = new Set(); }
    key(p, universe, host) { return `${p}|${universe}|${host || ''}`; }
    st(spec) { const k = this.key(spec.protocol, spec.universe, spec.host); if (!this.u.has(k)) this.u.set(k, { spec: { protocol: spec.protocol, universe: spec.universe, host: spec.host || '' }, data: new Float64Array(512), last: 0 }); return this.u.get(k); }
    // spec: { protocol, universe, host }; set: { channel: level }; secs: fade time (0 = at once); blackout: true sets every other channel to 0 too.
    apply(spec, set, secs, now, blackout = false) {
      const s = this.st(spec), to = new Float64Array(512);
      if (!blackout) to.set(s.data);
      for (const c of Object.keys(set)) to[c - 1] = set[c];
      this.fades = this.fades.filter(f => f.s !== s); // a new cue on this universe takes over from where the levels are now
      if (!(secs > 0)) { s.data.set(to); this.dirty.add(s); return; }
      this.fades.push({ s, from: Float64Array.from(s.data), to, t0: now, secs });
    }
    // Frames to send now: universes that changed (every tick while fading), plus a keepalive for each universe once a second.
    tick(now) {
      for (const f of this.fades) { const k = Math.min(1, (now - f.t0) / f.secs); for (let i = 0; i < 512; i++) f.s.data[i] = f.from[i] + (f.to[i] - f.from[i]) * k; this.dirty.add(f.s); }
      this.fades = this.fades.filter(f => now - f.t0 < f.secs);
      const out = [];
      for (const s of this.u.values()) {
        if (!this.dirty.has(s) && !(now - s.last >= 1)) continue;
        let n = 512; while (n > 1 && Math.round(s.data[n - 1]) === 0) n--; // trailing zeros are not sent
        out.push({ ...s.spec, data: Array.from(s.data.subarray(0, Math.max(n, 2)), v => Math.round(v)) }); s.last = now;
      }
      this.dirty.clear(); return out;
    }
    // For the dashboard: what each universe holds right now. Levels are whole numbers, trailing zeros trimmed (at least 1 slot); `fading` = a fade is running on it.
    snapshot() {
      return [...this.u.values()].map(s => { let n = 512; while (n > 1 && Math.round(s.data[n - 1]) === 0) n--; return { protocol: s.spec.protocol, universe: s.spec.universe, host: s.spec.host, levels: Array.from(s.data.subarray(0, n), v => Math.round(v)), fading: this.fades.some(f => f.s === s) }; })
        .sort((a, b) => a.protocol.localeCompare(b.protocol) || a.universe - b.universe || a.host.localeCompare(b.host));
    }
    get active() { return this.fades.length > 0; }
    clear() { this.u.clear(); this.fades = []; this.dirty.clear(); }
  }
  window.Lights = Lights; window.LightChannels = { parse: parseChannels };
})();
