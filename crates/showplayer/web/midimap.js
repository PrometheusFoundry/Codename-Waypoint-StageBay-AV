// MIDI in, the pure part (stage 2d of docs/stage2-show-control.md): decode raw MIDI bytes, match them against the operator's
// mappings, and turn a hit into the same OSC-style message the transport already understands ({address, args}).
// No Web MIDI, no DOM: the playback window feeds it bytes later. The MSC layout and command codes below are from our reading of
// the MIDI Show Control specification and are UNVERIFIED until checked against it (see the PR).
(function () {
  // ---------- voice messages ----------
  // -> { kind: 'noteon'|'noteoff'|'cc'|'pc'|'pressure'|'chpressure'|'bend', channel: 1..16, b1, b2 } | { kind: 'msc', ... } | null
  function decode(bytes) {
    const b = Array.from(bytes || []);
    if (!b.length) return null;
    if (b[0] === 0xF0) return decodeMsc(b);
    const s = b[0];
    if (s < 0x80 || s >= 0xF0) return null; // data byte without a status, or a system message we do not use
    const hi = s & 0xF0, channel = (s & 0x0F) + 1, b1 = b[1], b2 = b[2];
    const need = (hi === 0xC0 || hi === 0xD0) ? 2 : 3;
    if (b.length < need || b.slice(1, need).some(x => x > 0x7F)) return null;
    switch (hi) {
      case 0x80: return { kind: 'noteoff', channel, b1, b2 };
      case 0x90: return b2 === 0 ? { kind: 'noteoff', channel, b1, b2 } : { kind: 'noteon', channel, b1, b2 }; // velocity 0 = note off
      case 0xA0: return { kind: 'pressure', channel, b1, b2 };
      case 0xB0: return { kind: 'cc', channel, b1, b2 };
      case 0xC0: return { kind: 'pc', channel, b1, b2: 0 };
      case 0xD0: return { kind: 'chpressure', channel, b1, b2: 0 };
      case 0xE0: return { kind: 'bend', channel, b1, b2 };
    }
    return null;
  }

  // ---------- MIDI Show Control ----------
  // F0 7F <device> 02 <command format> <command> [data...] F7. Device 0x7F means every device.
  const MSC_COMMANDS = { 0x01: 'go', 0x02: 'stop', 0x03: 'resume', 0x04: 'timed_go', 0x05: 'load', 0x06: 'set', 0x07: 'fire', 0x08: 'all_off', 0x09: 'restore', 0x0A: 'reset', 0x0B: 'go_off' };
  function decodeMsc(b) {
    if (b.length < 6 || b[b.length - 1] !== 0xF7 || b[1] !== 0x7F || b[3] !== 0x02) return null;
    if (b.slice(1, -1).some(x => x > 0x7F)) return null;
    const device = b[2], format = b[4], command = MSC_COMMANDS[b[5]];
    if (!command) return null;
    // Cue number, list and path are ASCII digits and '.', separated by 0x00.
    const data = b.slice(6, -1), parts = [[]];
    for (const x of data) { if (x === 0) parts.push([]); else parts[parts.length - 1].push(x); }
    const str = (a) => a.length ? String.fromCharCode(...a) : '';
    return { kind: 'msc', device, format, command, q: str(parts[0]), qList: str(parts[1] || []), qPath: str(parts[2] || []) };
  }
  // MSC command -> workspace command. A cue number turns GO / STOP / LOAD into the per-cue forms.
  function mscToOsc(m, ourDevice = 'all') {
    if (ourDevice !== 'all' && m.device !== 0x7F && m.device !== ourDevice) return null;
    switch (m.command) {
      case 'go': return m.q ? { address: '/go', args: [m.q] } : { address: '/go', args: [] };
      case 'stop': return m.q ? { address: '/stop', args: [m.q] } : { address: '/stop', args: [] };
      case 'resume': return { address: '/resume', args: [] };
      case 'load': return m.q ? { address: '/select', args: [m.q] } : null;
      case 'all_off': return { address: '/stop', args: [] };
      case 'reset': return { address: '/reset', args: [] };
      default: return null; // timed_go, set, fire, restore, go_off: not supported yet
    }
  }

  // ---------- mappings ----------
  // A data byte in a mapping: a number, '>n', '<n' or 'any' (what the settings window will let the operator type).
  function byteMatches(spec, v) {
    if (spec === 'any' || spec === undefined || spec === null || spec === '') return true;
    const s = String(spec).trim();
    if (s === 'any') return true;
    if (s[0] === '>') { const n = parseInt(s.slice(1), 10); return Number.isFinite(n) && v > n; }
    if (s[0] === '<') { const n = parseInt(s.slice(1), 10); return Number.isFinite(n) && v < n; }
    const n = parseInt(s, 10); return Number.isFinite(n) && v === n;
  }
  const KINDS = { noteon: 'noteon', noteoff: 'noteoff', pc: 'pc', cc: 'cc' }; // the four types the workspace controls accept
  const COMMANDS = ['go', 'stop', 'panic', 'hardstop', 'pause', 'resume', 'togglepause', 'next', 'prev', 'reset'];
  // mapping: { command, kind, channel ('any' or 1..16, default: the listen channel), b1, b2 }
  function mappingMatches(map, msg, listenChannel = 'any') {
    if (!msg || !Object.hasOwn(KINDS, map.kind) || msg.kind !== map.kind || !COMMANDS.includes(map.command)) return false;
    const ch = map.channel === undefined || map.channel === '' ? listenChannel : map.channel;
    if (ch !== 'any' && Number(ch) !== msg.channel) return false;
    return byteMatches(map.b1, msg.b1) && (msg.kind === 'pc' || byteMatches(map.b2, msg.b2)); // a program change has no second byte
  }
  // cfg: { listenChannel: 'any'|1..16, mappings: [...], msc: { enabled, device: 'all'|0..127 } }  ->  [{address, args}]
  function midiToOsc(bytes, cfg = {}) {
    const msg = decode(bytes); if (!msg) return [];
    if (msg.kind === 'msc') { if (!(cfg.msc && cfg.msc.enabled)) return []; const o = mscToOsc(msg, cfg.msc.device === undefined ? 'all' : cfg.msc.device); return o ? [o] : []; }
    return (cfg.mappings || []).filter(m => mappingMatches(m, msg, cfg.listenChannel || 'any')).map(m => ({ address: '/' + m.command, args: [] }));
  }
  // Per-cue MIDI triggers (stage 2h): ids of the cues (flat list) whose own trigger matches this message. Same matching as the global controls.
  function cueTriggers(cues, msg, listenChannel = 'any') {
    if (!msg || msg.kind === 'msc') return [];
    return cues.filter(c => c.midiTrigOn === true && mappingMatches({ command: 'go', kind: c.midiTrigKind, channel: c.midiTrigChannel, b1: c.midiTrigB1, b2: c.midiTrigB2 }, msg, listenChannel)).map(c => c.id);
  }
  window.MidiMap = { cueTriggers, decode, mscToOsc, byteMatches, mappingMatches, midiToOsc, COMMANDS, MSC_COMMANDS };
})();
