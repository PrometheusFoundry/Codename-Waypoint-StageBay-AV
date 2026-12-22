// Standard MIDI File reader for the MIDI File cue (stage 2g of docs/stage2-show-control.md). Pure: bytes in, timed messages out.
// Supports formats 0 and 1 with ticks-per-quarter timing and tempo changes. SMPTE timing, format 2 and damaged files give { error }.
(function () {
  const MAX_BYTES = 5 * 1024 * 1024, MAX_EVENTS = 200000;
  const be = (b, i, n) => { let v = 0; for (let k = 0; k < n; k++) v = v * 256 + b[i + k]; return v; };

  // bytes: Uint8Array -> { events: [{ t (seconds), bytes: [..] }], duration, channels: [0..15] } or { error }
  function parse(bytes) {
    try { return parseOrThrow(bytes); } catch (e) { return { error: e.message || 'Not a MIDI file' }; }
  }
  function parseOrThrow(b) {
    if (!b || b.length < 14 || b.length > MAX_BYTES) throw new Error(b && b.length > MAX_BYTES ? 'MIDI file is over 5 MB' : 'Not a MIDI file');
    if (String.fromCharCode(b[0], b[1], b[2], b[3]) !== 'MThd' || be(b, 4, 4) < 6) throw new Error('Not a MIDI file');
    const format = be(b, 8, 2), ntrk = be(b, 10, 2), div = be(b, 12, 2);
    if (format > 1) throw new Error('Only MIDI file formats 0 and 1 are supported');
    if (div & 0x8000) throw new Error('SMPTE-timed MIDI files are not supported');
    if (!div) throw new Error('Bad MIDI file timing');
    let p = 8 + be(b, 4, 4);
    const raw = [], tempos = [{ tick: 0, us: 500000 }]; let count = 0;
    for (let trk = 0; trk < ntrk && p + 8 <= b.length; trk++) {
      const tag = String.fromCharCode(b[p], b[p + 1], b[p + 2], b[p + 3]), len = be(b, p + 4, 4); p += 8;
      const end = Math.min(p + len, b.length);
      if (tag !== 'MTrk') { p = end; continue; }
      let tick = 0, run = 0;
      const vlq = () => { let v = 0; for (let k = 0; k < 4; k++) { if (p >= end) throw new Error('MIDI track is cut short'); const c = b[p++]; v = v * 128 + (c & 0x7F); if (!(c & 0x80)) return v; } throw new Error('Bad MIDI delay'); };
      while (p < end) {
        tick += vlq(); if (p >= end) break;
        let st = b[p];
        if (st === 0xFF) { // meta
          const type = b[p + 1]; p += 2; const n = vlq();
          if (type === 0x51 && n === 3) tempos.push({ tick, us: be(b, p, 3) });
          p += n; if (type === 0x2F) break; continue;
        }
        if (st === 0xF0 || st === 0xF7) { p++; const n = vlq(); if (st === 0xF0) { raw.push({ tick, order: count++, bytes: [0xF0, ...b.slice(p, p + n)] }); } p += n; continue; }
        if (st & 0x80) { run = st; p++; } else if (!run) throw new Error('Bad MIDI data'); else st = run;
        const n = (st & 0xF0) === 0xC0 || (st & 0xF0) === 0xD0 ? 1 : 2;
        if (p + n > end) throw new Error('MIDI track is cut short');
        raw.push({ tick, order: count++, bytes: [st, ...b.slice(p, p + n)] }); p += n;
        if (count > MAX_EVENTS) throw new Error('MIDI file has too many events');
      }
      p = end;
    }
    tempos.sort((x, y) => x.tick - y.tick);
    // ticks -> seconds through the tempo map
    const toSec = (tick) => { let s = 0, last = 0, us = 500000; for (const t of tempos) { if (t.tick > tick) break; s += (t.tick - last) * us / 1e6 / div; last = t.tick; us = t.us; } return s + (tick - last) * us / 1e6 / div; };
    raw.sort((x, y) => x.tick - y.tick || x.order - y.order);
    const events = raw.map(e => ({ t: toSec(e.tick), bytes: e.bytes }));
    const chans = new Set(events.filter(e => e.bytes[0] < 0xF0).map(e => e.bytes[0] & 15));
    return { events, duration: events.length ? events[events.length - 1].t : 0, channels: [...chans].sort((x, y) => x - y) };
  }
  // CC 123 "all notes off" and CC 120 "all sound off" for each channel, sent when a MIDI file stops or pauses so no note hangs.
  const quiet = (channels) => channels.flatMap(c => [[0xB0 | c, 123, 0], [0xB0 | c, 120, 0]]);
  window.MidiFile = { parse, quiet, MAX_BYTES };
})();
