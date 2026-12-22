// Sample-accurate looping for audio cues. HTMLMediaElement loops leave a ~10 ms gap at every loop
// point; for looping audio cues the engine instead plays a decoded AudioBuffer through an
// AudioBufferSourceNode. BufferPlayer exposes the small part of the media-element API the engine
// uses (currentTime, duration, play/pause, loop, playbackRate, events), so the rest of the engine
// (fades, FX, VST, devamp, pause, seek) is unchanged.
(function () {
  const MAX_SECONDS = 600; // longer files keep using the media element (memory)
  const cache = new Map();  // `${file}|${rate}` -> Promise<AudioBuffer|null>

  function load(file, rate) {
    const key = `${file}|${rate}`;
    if (!cache.has(key)) {
      cache.set(key, (async () => {
        const res = await sp.readMedia(file);
        if (res.error) return null;
        const b = res.data;
        const ctx = new OfflineAudioContext(2, 1, rate);
        const buf = await ctx.decodeAudioData(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength));
        return buf.duration <= MAX_SECONDS ? buf : null;
      })().catch(() => null));
    }
    return cache.get(key);
  }
  // Synchronous lookup: the decoded buffer if it's ready, else null (and start loading it).
  const ready = new Map();
  function get(file, rate) {
    const key = `${file}|${rate}`;
    if (ready.has(key)) return ready.get(key);
    load(file, rate).then(buf => { if (buf) ready.set(key, buf); });
    return null;
  }

  class BufferPlayer {
    constructor(ctx, buffer, cue) {
      this.ctx = ctx; this.buffer = buffer;
      this.duration = buffer.duration;
      this.segStart = Math.min(cue.start || 0, buffer.duration);
      this.segEnd = cue.end > 0 && cue.end < buffer.duration ? cue.end : buffer.duration;
      this.output = ctx.createGain();
      this.readyState = 4; this.paused = true; this.error = null;
      this._loop = false; this._rate = 1; this._offset = this.segStart; this._src = null; this._stopAt = null;
      this._ls = {};
      // Slices (stage 8a): several parts of the file in order. Every slice is its own source, scheduled on the audio clock, so the joins are gapless.
      this.plan = null; this._pe0 = 0; this._srcs = []; this._devamped = false;
      if (Array.isArray(cue.slices) && cue.slices.length && window.Model) { const pl = window.Model.slicePlan(cue, buffer.duration); if (pl.slices.length) this.plan = pl; }
    }
    addEventListener(name, fn, opts) { (this._ls[name] = this._ls[name] || []).push({ fn, once: opts && opts.once }); }
    _emit(name) { const l = this._ls[name] || []; this._ls[name] = l.filter(x => !x.once); l.forEach(x => x.fn()); }

    get loop() { return this.plan ? (this.plan.infinite && !this._devamped && this._at(this._peNow()).i === this.plan.slices.length - 1) : this._loop; }
    set loop(v) {
      if (this.plan) { if (!v) this._devamp(); return; } // slices: a forever slice cannot be switched back on; false = finish this pass, then end (Devamp)
      v = !!v;
      if (v === this._loop) return;
      const pos = this.currentTime; // read with the old loop setting (wraps correctly)
      this._loop = v;
      if (!this._src || this.paused) return;
      if (!v) {
        // Turning the loop off mid-pass: finish the current pass, then end (Devamp / last loop).
        // Re-anchor the clock so currentTime keeps counting from here up to the out point.
        this._offset = pos; this._t0 = this.ctx.currentTime;
        this._stopAt = this._t0 + Math.max(0, this.segEnd - pos) / this._rate;
        this._src.stop(this._stopAt);
      } else this._restart(pos);
    }
    get playbackRate() { return this._rate; }
    set playbackRate(r) { if (r === this._rate) return; if (this.plan) { const pe = this._peNow(); this._rate = r; if (!this.paused) this._planStart(pe); else this._pe0 = pe; return; } const pos = this.currentTime; this._rate = r; if (!this.paused) this._restart(pos); }

    get currentTime() {
      if (this.plan) { const a = this._at(this._peNow()), s = this.plan.slices[a.i]; return a.done ? s.end : s.start + (a.within % s.len); }
      if (this.paused || !this._src) return this._offset;
      let p = this._offset + (this.ctx.currentTime - this._t0) * this._rate;
      const len = this.segEnd - this.segStart;
      if (this._loop && p >= this.segEnd && len > 0) p = this.segStart + ((p - this.segStart) % len);
      return Math.min(p, this.segEnd);
    }
    set currentTime(t) {
      if (this.plan) { const pe = this._peFor(t); if (this.paused) this._pe0 = pe; else this._planStart(pe); return; }
      t = Math.max(0, Math.min(this.duration, t));
      if (this.paused) this._offset = t; else this._restart(t);
    }

    _restart(pos) {
      if (this.plan) { this._planStart(this._peFor(pos)); return; }
      this._kill();
      const s = this.ctx.createBufferSource();
      s.buffer = this.buffer;
      s.playbackRate.value = this._rate;
      s.loop = this._loop; s.loopStart = this.segStart; s.loopEnd = this.segEnd;
      s.connect(this.output);
      s.onended = () => { if (this._src === s) { this._src = null; this.paused = true; this._offset = this.segEnd; this._emit('ended'); } };
      this._offset = pos; this._t0 = this.ctx.currentTime;
      s.start(0, pos);
      if (!this._loop) s.stop(this._t0 + Math.max(0, this.segEnd - pos) / this._rate);
      this._src = s;
    }
    // In / out points changed while playing (trim handles on the waveform): apply them to the sound now.
    setSegment(start, end) {
      if (this.plan) return; // slices have their own points
      const s0 = Math.min(start || 0, this.duration), e0 = end > 0 && end < this.duration ? end : this.duration;
      if (Math.abs(s0 - this.segStart) < 1e-6 && Math.abs(e0 - this.segEnd) < 1e-6) return;
      if (e0 - s0 < 0.01) return;
      const pos = this.currentTime; // true position, read with the old points
      this.segStart = s0; this.segEnd = e0;
      if (this.paused || !this._src) { if (this._offset > e0) this._offset = s0; return; }
      if (pos >= e0) { this._restart(s0); return; }                  // past the new out point: jump to the in point
      if (this._loop) {                                               // keep playing; loop on the new region
        this._src.loopStart = s0; this._src.loopEnd = e0;
        this._offset = pos; this._t0 = this.ctx.currentTime;          // re-anchor the clock to the new region
      } else this._restart(pos);                                      // reschedule the stop at the new out point
    }
    // ---- slices ----
    _peNow() { return this.paused || !this._src ? this._pe0 : Math.min(this.plan.total, this._pe0 + (this.ctx.currentTime - this._t0) * this._rate); }
    // Plan position (file seconds counted over all passes) -> { i: slice, within: seconds into that slice's passes, done }.
    _at(pe) {
      const S = this.plan.slices; let cum = 0;
      for (let i = 0; i < S.length; i++) { const span = S[i].loops ? S[i].loops * S[i].len : Infinity; if (pe < cum + span) return { i, within: pe - cum, done: false }; cum += span; }
      const l = S.length - 1; return { i: l, within: S[l].len * S[l].loops, done: true };
    }
    // A file time (a seek, or the cue's old in point) -> plan position: the first slice that contains it, else the start of the plan.
    _peFor(t) {
      const S = this.plan.slices; let cum = 0;
      for (const s of S) { if (t >= s.start && t < s.end) return cum + (t - s.start); cum += s.loops ? s.loops * s.len : Infinity; if (!isFinite(cum)) break; }
      return 0;
    }
    _planStart(pe) {
      this._kill(); this._devamped = false;
      const S = this.plan.slices, a = this._at(pe);
      if (a.done) { this._pe0 = this.plan.total; this.paused = true; this._emit('ended'); return; }
      const t0 = this.ctx.currentTime, r = this._rate; let tt = t0, last = null;
      this._t0 = t0; this._pe0 = pe;
      for (let i = a.i; i < S.length; i++) {
        const s = S[i], span = s.loops ? s.loops * s.len : Infinity, from = i === a.i ? a.within : 0, left = span - from;
        const src = this.ctx.createBufferSource();
        src.buffer = this.buffer; src.playbackRate.value = r; src.connect(this.output);
        src.loop = s.loops !== 1; src.loopStart = s.start; src.loopEnd = s.end; // a single pass needs no loop; repeats loop and the duration below stops them
        const off = s.start + (from % s.len);
        if (isFinite(left)) src.start(tt, off, left); else src.start(tt, off);
        tt += isFinite(left) ? left / r : 0; src._planEnd = tt;
        this._srcs.push(src); last = src;
        if (!isFinite(left)) break;
      }
      this._src = last;
      last.onended = () => { if (this._src === last) { this._src = null; this.paused = true; this._pe0 = this.plan.total; this._emit('ended'); } };
    }
    // Devamp on slices: stop the forever slice at the end of the pass it is playing.
    _devamp() {
      if (!this.plan || !this.plan.infinite || this._devamped || !this._src) return;
      const a = this._at(this._peNow()); if (a.i !== this.plan.slices.length - 1) return;
      const s = this.plan.slices[a.i]; this._devamped = true;
      this._src.stop(this.ctx.currentTime + (s.len - (a.within % s.len)) / this._rate);
    }
    // Where the cue is, for the clock displays.
    planTiming() {
      const pe = this._peNow(), a = this._at(pe), s = this.plan.slices[a.i], inf = this.plan.infinite && !this._devamped;
      return { elapsed: pe / this._rate, total: inf ? Infinity : (this.plan.infinite ? (pe + (s.len - (a.within % s.len))) / this._rate : this.plan.total / this._rate), infinite: inf, loopPos: (a.within % s.len) / s.len, segLen: s.len };
    }
    _kill() { if (this.plan) { for (const s of this._srcs) { s.onended = null; try { s.stop(); } catch {} try { s.disconnect(); } catch {} } this._srcs = []; this._src = null; return; }
      if (this._src) { const s = this._src; this._src = null; s.onended = null; try { s.stop(); } catch {} s.disconnect(); } }

    play() { if (this.paused) { this.paused = false; if (this.plan) this._planStart(this._pe0); else this._restart(this._offset); } return Promise.resolve(); }
    pause() { if (!this.paused) { if (this.plan) this._pe0 = this._peNow(); else this._offset = this.currentTime; this.paused = true; this._kill(); } }
    removeAttribute() {}
    load() { this._kill(); this.paused = true; try { this.output.disconnect(); } catch {} }
  }

  window.BufferPlayer = BufferPlayer;
  window.LoopBuffers = { get, load, MAX_SECONDS };
})();
