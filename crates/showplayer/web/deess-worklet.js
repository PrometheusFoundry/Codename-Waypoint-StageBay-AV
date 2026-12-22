// De-esser (dynamic EQ). Detection: mono sum → high-pass (hp) → low-pass (lp) → band-pass at
// freq/Q → envelope follower. Above threshold the gain reduction (ratio 4:1, max 20 dB) is applied as
// a peaking-EQ cut at freq/Q on both channels, so only the sibilant band is turned down.
// All frequencies 20 Hz – 20 kHz (clamped below Nyquist). Reports gain reduction for the meter.
const RATIO = 4, MAX_GR = 20, BLOCK = 32;

class Biquad {
  constructor() { this.b0 = 1; this.b1 = 0; this.b2 = 0; this.a1 = 0; this.a2 = 0; this.x1 = 0; this.x2 = 0; this.y1 = 0; this.y2 = 0; }
  set(b0, b1, b2, a0, a1, a2) { this.b0 = b0 / a0; this.b1 = b1 / a0; this.b2 = b2 / a0; this.a1 = a1 / a0; this.a2 = a2 / a0; }
  run(x) {
    const y = this.b0 * x + this.b1 * this.x1 + this.b2 * this.x2 - this.a1 * this.y1 - this.a2 * this.y2;
    this.x2 = this.x1; this.x1 = x; this.y2 = this.y1; this.y1 = y;
    return y;
  }
}
// RBJ audio-EQ-cookbook coefficients.
function design(bq, type, f, q, sr, gainDb = 0) {
  f = Math.max(20, Math.min(f, sr * 0.45));
  const w = 2 * Math.PI * f / sr, cs = Math.cos(w), al = Math.sin(w) / (2 * q);
  if (type === 'hp') bq.set((1 + cs) / 2, -(1 + cs), (1 + cs) / 2, 1 + al, -2 * cs, 1 - al);
  else if (type === 'lp') bq.set((1 - cs) / 2, 1 - cs, (1 - cs) / 2, 1 + al, -2 * cs, 1 - al);
  else if (type === 'bp') bq.set(al, 0, -al, 1 + al, -2 * cs, 1 - al);
  else { const A = Math.pow(10, gainDb / 40); bq.set(1 + al * A, -2 * cs, 1 - al * A, 1 + al / A, -2 * cs, 1 - al / A); }
}

class SpDeess extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: 'enabled', defaultValue: 1, minValue: 0, maxValue: 1, automationRate: 'k-rate' },
      { name: 'threshold', defaultValue: -30, minValue: -80, maxValue: 0, automationRate: 'k-rate' },
      { name: 'freq', defaultValue: 6500, minValue: 20, maxValue: 20000, automationRate: 'k-rate' },
      { name: 'q', defaultValue: 2, minValue: 0.1, maxValue: 20, automationRate: 'k-rate' },
      { name: 'hp', defaultValue: 3000, minValue: 20, maxValue: 20000, automationRate: 'k-rate' },
      { name: 'lp', defaultValue: 12000, minValue: 20, maxValue: 20000, automationRate: 'k-rate' },
      // Listen: hear only the band the de-esser is detecting (Freq / Q), to tune it by ear.
      { name: 'listen', defaultValue: 0, minValue: 0, maxValue: 1, automationRate: 'k-rate' },
    ];
  }
  constructor() {
    super(); this.alive = true; this.port.onmessage = (e) => { if (e.data === 'stop') this.alive = false; }; /* stopped when its cue ends */
    this.hp = new Biquad(); this.lp = new Biquad(); this.bp = new Biquad();
    this.eq = [new Biquad(), new Biquad()];
    this.lbp = [new Biquad(), new Biquad()];
    this.env = 0; this.gr = 0; this.key = ''; this.eqGain = null;
    this.att = Math.exp(-1 / (0.001 * sampleRate));   // 1 ms attack
    this.rel = Math.exp(-1 / (0.06 * sampleRate));    // 60 ms release
    this.grMax = 0; this.lastReport = 0;
  }
  process(inputs, outputs, p) {
    if (!this.alive) return false; // cue ended: let the processor be freed now
    const inp = inputs[0] || [], out = outputs[0];
    const L = inp[0], R = inp[1] || inp[0];
    const oL = out[0], oR = out[1] || out[0];
    const n = oL.length;
    if (!L) { oL.fill(0); if (oR !== oL) oR.fill(0); return true; }
    const on = p.enabled[0] > 0.5;
    const thr = p.threshold[0], f = p.freq[0], q = p.q[0];
    const key = `${p.hp[0]}|${p.lp[0]}|${f}|${q}`;
    if (key !== this.key) {
      this.key = key; this.eqGain = null;
      design(this.hp, 'hp', p.hp[0], 0.707, sampleRate);
      design(this.lp, 'lp', p.lp[0], 0.707, sampleRate);
      design(this.bp, 'bp', f, q, sampleRate);
      design(this.lbp[0], 'bp', f, q, sampleRate); design(this.lbp[1], 'bp', f, q, sampleRate);
    }
    const listen = p.listen[0] > 0.5;
    for (let i = 0; i < n; i += BLOCK) {
      const end = Math.min(n, i + BLOCK);
      // Detection over this block.
      for (let j = i; j < end; j++) {
        const s = this.bp.run(this.lp.run(this.hp.run(0.5 * (L[j] + R[j]))));
        const a = Math.abs(s);
        this.env = a > this.env ? this.att * this.env + (1 - this.att) * a : this.rel * this.env + (1 - this.rel) * a;
      }
      const lvl = 20 * Math.log10(this.env + 1e-9);
      const gr = on ? Math.min(MAX_GR, Math.max(0, (lvl - thr) * (1 - 1 / RATIO))) : 0;
      this.gr = gr;
      if (gr > this.grMax) this.grMax = gr;
      if (this.eqGain === null || Math.abs(gr - this.eqGain) > 0.05) {
        this.eqGain = gr;
        design(this.eq[0], 'peak', f, q, sampleRate, -gr);
        design(this.eq[1], 'peak', f, q, sampleRate, -gr);
      }
      if (listen) {
        for (let j = i; j < end; j++) { oL[j] = this.lbp[0].run(L[j]); const r = this.lbp[1].run(R[j]); if (oR !== oL) oR[j] = r; }
      } else for (let j = i; j < end; j++) {
        oL[j] = this.eq[0].run(L[j]);
        const r = this.eq[1].run(R[j]);
        if (oR !== oL) oR[j] = r;
      }
    }
    this.lastReport += n;
    if (this.lastReport >= sampleRate * 0.04) { this.port.postMessage(this.grMax); this.grMax = 0; this.lastReport = 0; }
    return true;
  }
}
registerProcessor('sp-deess', SpDeess);
