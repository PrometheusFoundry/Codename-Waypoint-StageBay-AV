// One-knob background denoiser for vocals (spectral noise reduction).
// STFT with 1024-point frames, 50 % overlap and sqrt-Hann windows (perfect reconstruction).
// The noise floor is tracked per frequency bin with a minimum follower, so steady hiss, hum and room
// tone are learned automatically while speech/singing (which comes and goes) is kept.
// "amount" (0..1) sets both how hard the noise is subtracted and how deep it may be attenuated.
// Latency: 1024 samples (≈ 21 ms at 48 kHz), constant whether amount is 0 or not.
const N = 1024, HOP = N / 2, BINS = N / 2 + 1;

class FFT {
  constructor(n) {
    this.n = n;
    this.rev = new Uint32Array(n);
    const bits = Math.log2(n);
    for (let i = 0; i < n; i++) { let r = 0; for (let b = 0; b < bits; b++) r |= ((i >> b) & 1) << (bits - 1 - b); this.rev[i] = r; }
    this.cos = new Float32Array(n / 2); this.sin = new Float32Array(n / 2);
    for (let i = 0; i < n / 2; i++) { this.cos[i] = Math.cos(2 * Math.PI * i / n); this.sin[i] = Math.sin(2 * Math.PI * i / n); }
  }
  // In-place complex FFT; inverse = conjugate twiddles (caller scales by 1/n).
  run(re, im, inverse) {
    const n = this.n, rev = this.rev;
    for (let i = 0; i < n; i++) { const j = rev[i]; if (j > i) { let t = re[i]; re[i] = re[j]; re[j] = t; t = im[i]; im[i] = im[j]; im[j] = t; } }
    for (let size = 2; size <= n; size <<= 1) {
      const half = size >> 1, step = n / size;
      for (let s = 0; s < n; s += size) {
        for (let k = 0; k < half; k++) {
          const c = this.cos[k * step], sn = inverse ? this.sin[k * step] : -this.sin[k * step];
          const a = s + k, b = a + half;
          const tr = re[b] * c - im[b] * sn, ti = re[b] * sn + im[b] * c;
          re[b] = re[a] - tr; im[b] = im[a] - ti; re[a] += tr; im[a] += ti;
        }
      }
    }
  }
}

class SpDenoise extends AudioWorkletProcessor {
  static get parameterDescriptors() { return [{ name: 'amount', defaultValue: 0, minValue: 0, maxValue: 1, automationRate: 'k-rate' }]; }
  constructor() {
    super(); this.alive = true; this.port.onmessage = (e) => { if (e.data === 'stop') this.alive = false; }; /* stopped when its cue ends */
    this.fft = new FFT(N);
    this.win = new Float32Array(N);
    for (let i = 0; i < N; i++) this.win[i] = Math.sqrt(0.5 - 0.5 * Math.cos(2 * Math.PI * i / N));
    this.inBuf = [new Float32Array(N), new Float32Array(N)];
    this.ola = [new Float32Array(N), new Float32Array(N)];
    this.outQ = [new Float32Array(N * 2), new Float32Array(N * 2)];
    this.outLen = 0; this.inFill = 0;
    this.re = [new Float32Array(N), new Float32Array(N)]; this.im = [new Float32Array(N), new Float32Array(N)];
    this.ps = new Float32Array(BINS); this.noise = new Float32Array(BINS); this.gain = new Float32Array(BINS).fill(1);
    this.g2 = new Float32Array(BINS);
    this.prior = new Float32Array(BINS).fill(1);
    this.frames = 0;
    // Prime the output with one frame of silence so latency is constant from the first sample.
    this.outLen = N - HOP;
  }

  // Output of one frame: overlap-add the (filtered) frame and queue the finished HOP samples.
  emit(yL, yR, scale) {
    const w = this.win, y = [yL, yR];
    for (let c = 0; c < 2; c++) {
      const ola = this.ola[c], src = y[c];
      for (let i = 0; i < N; i++) ola[i] += src[i] * scale * w[i];
      this.outQ[c].set(ola.subarray(0, HOP), this.outLen);
      ola.copyWithin(0, HOP); ola.fill(0, N - HOP);
      this.inBuf[c].copyWithin(0, HOP);
    }
    this.outLen += HOP;
    this.inFill -= HOP;
    this.frames++;
  }

  frame(amount) {
    const w = this.win, bL = this.inBuf[0], bR = this.inBuf[1];
    // Amount 0: the analysis/synthesis windows reconstruct the input exactly, so skip the FFTs (same delay).
    if (amount <= 0) {
      const xL = this.re[1], xR = this.im[1];
      for (let i = 0; i < N; i++) { xL[i] = bL[i] * w[i]; xR[i] = bR[i] * w[i]; }
      this.frames = 0; this.gain.fill(1); this.prior.fill(1); // re-learn from scratch when turned up again
      this.emit(xL, xR, 1);
      return;
    }
    // Both channels in ONE complex FFT (left = real part, right = imaginary part). The gain curve is real and
    // the same for both channels, so the filtered pair also comes back from ONE inverse FFT: half the work.
    const r = this.re[0], m = this.im[0];
    for (let i = 0; i < N; i++) { r[i] = bL[i] * w[i]; m[i] = bR[i] * w[i]; }
    this.fft.run(r, m, false);
    // Linked stereo: one gain curve from the average power keeps the image stable.
    const ps = this.ps, noise = this.noise, gain = this.gain, prior = this.prior;
    // V8: gentler, more natural. Wiener gain from a decision-directed a-priori SNR (smooth, no
    // "underwater" musical noise), mild over-subtraction, and a reduction limit that grows slowly:
    // 40 % ≈ −7 dB max, 100 % ≈ −18 dB max.
    const over = 1 + amount, floor = Math.pow(10, -(amount * 18) / 20);
    for (let k = 0; k < BINS; k++) {
      // Average power of left and right from the packed spectrum: (|X[k]|² + |X[N−k]|²) / 4.
      const j = k === 0 ? 0 : N - k;
      const p = 0.25 * (r[k] * r[k] + m[k] * m[k] + r[j] * r[j] + m[j] * m[j]) + 1e-12;
      ps[k] = this.frames === 0 ? p : 0.7 * ps[k] + 0.3 * p;
      // Noise tracker: averages the power of bins that look like noise only (below 4× the estimate);
      // louder bins (voice) are excluded, and the estimate creeps up (≈ +30 %/s) if the background
      // gets louder. A minimum tracker would sit far below the real noise level.
      // An estimate stuck near zero (the node often starts on digital silence before the media
      // plays) is reset to the current level; otherwise it would take a minute to climb back.
      if (this.frames === 0 || noise[k] < 1e-10) noise[k] = ps[k];
      else if (ps[k] < noise[k]) noise[k] = 0.85 * noise[k] + 0.15 * ps[k];
      else if (ps[k] < 4 * noise[k]) noise[k] = 0.93 * noise[k] + 0.07 * ps[k];
      else noise[k] *= 1.003;
      const post = p / noise[k];
      // A-priori SNR: mostly last frame's cleaned estimate, a little of this frame's excess.
      const xi = 0.92 * gain[k] * gain[k] * prior[k] + 0.08 * Math.max(0, post - 1);
      prior[k] = post;
      let g = amount > 0 ? xi / (xi + over) : 1;
      g = 0.35 * gain[k] + 0.65 * g; // light extra smoothing over time
      if (g < floor) g = floor;
      if (g > 1) g = 1;
      gain[k] = g;
    }
    const g2 = this.g2;
    // Smooth across frequency (5-tap): softer, less "phasey" result.
    for (let k = 0; k < BINS; k++) {
      const a = gain[Math.max(0, k - 2)], b = gain[Math.max(0, k - 1)], d = gain[Math.min(BINS - 1, k + 1)], e = gain[Math.min(BINS - 1, k + 2)];
      g2[k] = 0.1 * a + 0.2 * b + 0.4 * gain[k] + 0.2 * d + 0.1 * e;
    }
    // Same real gain on bin k and its mirror N−k → after the inverse FFT, real part = left, imaginary = right.
    for (let k = 0; k < BINS; k++) {
      const g = g2[k]; r[k] *= g; m[k] *= g;
      if (k > 0 && k < N / 2) { r[N - k] *= g; m[N - k] *= g; }
    }
    this.fft.run(r, m, true);
    this.emit(r, m, 1 / N);
  }

  process(inputs, outputs, params) {
    if (!this.alive) return false; // cue ended: let the processor be freed now
    const inp = inputs[0] || [], out = outputs[0];
    const L = inp[0], R = inp[1] || inp[0];
    const n = out[0].length, amount = params.amount[0];
    for (let i = 0; i < n; i++) {
      this.inBuf[0][N - HOP + this.inFill] = L ? L[i] : 0;
      this.inBuf[1][N - HOP + this.inFill] = R ? R[i] : 0;
      if (++this.inFill === HOP) this.frame(amount);
    }
    const oL = out[0], oR = out[1] || out[0];
    const take = Math.min(n, this.outLen);
    oL.set(this.outQ[0].subarray(0, take)); oR.set(this.outQ[1].subarray(0, take));
    for (let i = take; i < n; i++) { oL[i] = 0; oR[i] = 0; }
    this.outQ[0].copyWithin(0, take, this.outLen); this.outQ[1].copyWithin(0, take, this.outLen);
    this.outLen -= take;
    return true;
  }
}
registerProcessor('sp-denoise', SpDenoise);
