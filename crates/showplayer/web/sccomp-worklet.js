// Sidechain compressor: input 0 = the cue's own audio (compressed), input 1 = the key (another cue's
// audio, e.g. a voice ducking music). Peak detector on the key → soft-knee gain computer → attack /
// release smoothing → gain applied to the main signal. Reports gain reduction (dB) for the GR meter.
// Used only while a sidechain cue is chosen; otherwise the built-in compressor is used.
class SpScComp extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: 'threshold', defaultValue: -24, minValue: -80, maxValue: 0, automationRate: 'k-rate' },
      { name: 'ratio', defaultValue: 4, minValue: 1, maxValue: 30, automationRate: 'k-rate' },
      { name: 'attack', defaultValue: 0.003, minValue: 0.0001, maxValue: 1, automationRate: 'k-rate' },
      { name: 'release', defaultValue: 0.25, minValue: 0.005, maxValue: 3, automationRate: 'k-rate' },
      { name: 'knee', defaultValue: 6, minValue: 0, maxValue: 24, automationRate: 'k-rate' },
    ];
  }
  constructor() { super(); this.alive = true; this.port.onmessage = (e) => { if (e.data === 'stop') this.alive = false; }; /* stopped when its cue ends */ this.env = 0; this.gr = 0; this.n = 0; }
  process(inputs, outputs, p) {
    if (!this.alive) return false; // cue ended: let the processor be freed now
    const main = inputs[0] || [], key = inputs[1] || [], out = outputs[0];
    const T = p.threshold[0], R = Math.max(1, p.ratio[0]), K = p.knee[0];
    const aC = Math.exp(-1 / (Math.max(1e-4, p.attack[0]) * sampleRate)), rC = Math.exp(-1 / (Math.max(0.005, p.release[0]) * sampleRate));
    const len = out[0].length;
    for (let i = 0; i < len; i++) {
      // key level: peak of its channels (silence if no key is connected)
      let k = 0;
      for (let c = 0; c < key.length; c++) { const v = Math.abs(key[c][i]); if (v > k) k = v; }
      const x = k > 1e-6 ? 20 * Math.log10(k) : -120;
      // soft-knee static curve → wanted reduction in dB (positive)
      let red = 0;
      const over = x - T;
      if (K > 0 && 2 * over > -K && 2 * over < K) red = (1 / R - 1) * Math.pow(over + K / 2, 2) / (2 * K) * -1;
      else if (over >= K / 2) red = over * (1 - 1 / R);
      // smooth: attack when reduction grows, release when it falls
      this.env = red > this.env ? aC * this.env + (1 - aC) * red : rC * this.env + (1 - rC) * red;
      const g = Math.pow(10, -this.env / 20);
      for (let c = 0; c < out.length; c++) { const src = main[c] || main[0]; out[c][i] = src ? src[i] * g : 0; }
    }
    if (++this.n % 8 === 0) this.port.postMessage(this.env);
    return true;
  }
}
registerProcessor('sp-sccomp', SpScComp);
