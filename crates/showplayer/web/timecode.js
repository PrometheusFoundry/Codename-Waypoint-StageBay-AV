// Timecode maths and MIDI Timecode (MTC), stage 6 of docs/qlab5-parity.md. Pure: no timers, no ports.
// Rates: 24, 25, 29.97 (drop frame) and 30. LTC (audio) is not handled here. The MTC piece layout follows our reading of the MIDI
// specification and is UNVERIFIED until checked against a real MTC source.
(function () {
  const RATES = { '24': { fps: 24, df: false, real: 24 }, '25': { fps: 25, df: false, real: 25 }, '29.97': { fps: 30, df: true, real: 30000 / 1001 }, '30': { fps: 30, df: false, real: 30 } };
  const MTC_ID = ['24', '25', '29.97', '30'];
  const rateOf = (r) => RATES[String(r)] || null;
  const DAY = (r) => 24 * 3600 * r.fps - (r.df ? 2 * (24 * 60 - 24 * 6) : 0); // frames in 24 h

  // { h, m, s, f } -> frame count since 00:00:00:00, or null when the timecode cannot exist (e.g. 00:01:00;00 in drop frame)
  function toFrames(tc, rate) {
    const r = rateOf(rate); if (!r || !tc) return null;
    const { h, m, s, f } = tc;
    if (![h, m, s, f].every(Number.isInteger) || h < 0 || h > 23 || m < 0 || m > 59 || s < 0 || s > 59 || f < 0 || f >= r.fps) return null;
    if (r.df && s === 0 && f < 2 && m % 10 !== 0) return null; // those two numbers are skipped at the start of most minutes
    const tm = h * 60 + m;
    return ((tm * 60) + s) * r.fps + f - (r.df ? 2 * (tm - Math.floor(tm / 10)) : 0);
  }
  function fromFrames(n, rate) {
    const r = rateOf(rate); if (!r || !Number.isFinite(n)) return null;
    n = ((Math.floor(n) % DAY(r)) + DAY(r)) % DAY(r);
    if (r.df) { const d = Math.floor(n / 17982), m = n % 17982; n += 18 * d + (m < 2 ? 0 : 2 * Math.floor((m - 2) / 1798)); }
    const f = n % r.fps, s = Math.floor(n / r.fps) % 60, m = Math.floor(n / (r.fps * 60)) % 60, h = Math.floor(n / (r.fps * 3600)) % 24;
    return { h, m, s, f };
  }
  const p2 = (n) => String(n).padStart(2, '0');
  const format = (tc, rate) => { const r = rateOf(rate); return tc && r ? `${p2(tc.h)}:${p2(tc.m)}:${p2(tc.s)}${r.df ? ';' : ':'}${p2(tc.f)}` : ''; };
  // "01:02:03:04", "1:2:3;4", "01.02.03.04", or just "90" meaning 90 frames. -> { h, m, s, f } or null
  function parse(text, rate) {
    const r = rateOf(rate); if (!r) return null;
    const t = String(text == null ? '' : text).trim(); let tc;
    const m = /^(\d{1,2})[:.;](\d{1,2})[:.;](\d{1,2})[:.;](\d{1,2})$/.exec(t);
    if (m) tc = { h: +m[1], m: +m[2], s: +m[3], f: +m[4] };
    else if (/^\d{1,7}$/.test(t)) return fromFrames(+t, rate);
    else return null;
    return toFrames(tc, rate) === null ? null : tc;
  }
  // The trigger fires when the clock moves forward over it. A jump of more than maxJump frames is a locate, not a pass, so it fires nothing.
  const crossed = (prev, cur, trig, maxJump) => Number.isFinite(prev) && Number.isFinite(cur) && Number.isFinite(trig) && prev < trig && trig <= cur && cur - prev <= maxJump;

  // ---- MTC ----
  // 8 quarter-frame messages [0xF1, data] describing the frame N (piece 0 starts that frame); a receiver adds 2 frames after piece 7.
  function quarterFrames(frames, rate) {
    const r = rateOf(rate), tc = fromFrames(frames, rate); if (!r || !tc) return [];
    const id = MTC_ID.indexOf(String(rate)), n = [tc.f & 15, tc.f >> 4, tc.s & 15, tc.s >> 4, tc.m & 15, tc.m >> 4, tc.h & 15, (tc.h >> 4) | (id << 1)];
    return n.map((v, p) => [0xF1, (p << 4) | v]);
  }
  // Universal real-time "full frame" message: tells a listener where the clock is right now (sent when starting or jumping).
  function fullFrame(frames, rate, device = 0x7F) {
    const tc = fromFrames(frames, rate), id = MTC_ID.indexOf(String(rate)); if (!tc) return [];
    return [0xF0, 0x7F, device & 0x7F, 0x01, 0x01, (id << 5) | tc.h, tc.m, tc.s, tc.f, 0xF7];
  }
  class MtcReader {
    constructor() { this.reset(); }
    reset() { this.next = 0; this.n = new Array(8).fill(0); }
    // bytes of one MIDI message -> { frames, rate, tc } when a new position is known, else null
    feed(bytes) {
      if (!bytes || !bytes.length) return null;
      if (bytes[0] === 0xF1 && bytes.length >= 2) {
        const p = (bytes[1] >> 4) & 7, v = bytes[1] & 15;
        if (p !== this.next) { this.next = p === 0 ? 1 : 0; if (p === 0) this.n[0] = v; return null; } // lost one: start again from piece 0
        this.n[p] = v; this.next = p + 1;
        if (p < 7) return null;
        this.next = 0;
        const id = (this.n[7] >> 1) & 3, rate = MTC_ID[id], tc = { f: this.n[0] | (this.n[1] << 4), s: this.n[2] | (this.n[3] << 4), m: this.n[4] | (this.n[5] << 4), h: this.n[6] | ((this.n[7] & 1) << 4) };
        const base = toFrames(tc, rate); if (base === null) return null;
        const r = rateOf(rate), frames = (base + 2) % DAY(r);
        return { frames, rate, tc: fromFrames(frames, rate) };
      }
      if (bytes.length >= 10 && bytes[0] === 0xF0 && bytes[1] === 0x7F && bytes[3] === 0x01 && bytes[4] === 0x01) {
        const rate = MTC_ID[(bytes[5] >> 5) & 3], tc = { h: bytes[5] & 31, m: bytes[6], s: bytes[7], f: bytes[8] }, frames = toFrames(tc, rate);
        this.next = 0; return frames === null ? null : { frames, rate, tc };
      }
      return null;
    }
  }
  window.Timecode = { RATES, rateOf, toFrames, fromFrames, format, parse, crossed, quarterFrames, fullFrame, MtcReader };
})();
