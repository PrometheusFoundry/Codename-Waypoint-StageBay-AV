// MIDI cue messages (stage 2e of docs/stage2-show-control.md): turn a MIDI cue's settings into the bytes to send. Pure.
// The MSC layout and command codes are our reading of the MIDI Show Control specification: UNVERIFIED until checked against it.
(function () {
  const VOICE = { noteoff: 0x80, noteon: 0x90, pressure: 0xA0, cc: 0xB0, pc: 0xC0, chpressure: 0xD0, bend: 0xE0 };
  const MSC = { go: 0x01, stop: 0x02, resume: 0x03, load: 0x05, all_off: 0x08, reset: 0x0A };
  const int = (v, lo, hi) => { const n = typeof v === 'number' ? v : parseInt(v, 10); return Number.isInteger(n) && n >= lo && n <= hi ? n : null; };
  const ascii = (s) => Array.from(String(s), c => c.charCodeAt(0));

  // Hex text such as "F0 7F 7F 06 01 F7" (spaces, commas or none between bytes; F0 and F7 are added when left out).
  function parseSysex(text) {
    const t = String(text || '').replace(/0x/gi, '').replace(/[\s,]+/g, '');
    if (!t || t.length % 2 || /[^0-9a-f]/i.test(t)) return { error: 'SysEx must be pairs of hex digits' };
    let b = t.match(/../g).map(x => parseInt(x, 16));
    if (b[0] !== 0xF0) b = [0xF0, ...b];
    if (b[b.length - 1] !== 0xF7) b = [...b, 0xF7];
    if (b.slice(1, -1).some(x => x > 0x7F)) return { error: 'SysEx data bytes must be 00 to 7F' };
    if (b.length > 1024) return { error: 'SysEx is longer than 1024 bytes' };
    return { bytes: b };
  }
  // -> { bytes } or { error }
  function encodeCue(c) {
    if (c.midiType === 'sysex') return parseSysex(c.sysex);
    if (c.midiType === 'msc') {
      const code = MSC[c.mscCmd], dev = int(c.mscDevice, 0, 127);
      if (code === undefined || dev === null) return { error: 'bad MSC command or device' };
      for (const q of [c.mscQ, c.mscList, c.mscPath]) if (!/^[0-9.]*$/.test(q || '')) return { error: 'cue numbers in MSC are digits and dots' };
      let data = ascii(c.mscQ || '');
      if (c.mscList || c.mscPath) data = [...data, 0, ...ascii(c.mscList || ''), ...(c.mscPath ? [0, ...ascii(c.mscPath)] : [])];
      return { bytes: [0xF0, 0x7F, dev, 0x02, 0x01, code, ...data, 0xF7] };
    }
    const st = VOICE[c.midiCmd], ch = int(c.midiChannel, 1, 16), b1 = int(c.midiB1, 0, 127), b2 = int(c.midiB2, 0, 127);
    if (st === undefined || ch === null || b1 === null) return { error: 'bad MIDI message' };
    if (c.midiCmd === 'pc' || c.midiCmd === 'chpressure') return { bytes: [st | (ch - 1), b1] };
    if (b2 === null) return { error: 'bad MIDI message' };
    return { bytes: [st | (ch - 1), b1, b2] };
  }
  window.MidiOut = { encodeCue, parseSysex, VOICE, MSC };
})();
