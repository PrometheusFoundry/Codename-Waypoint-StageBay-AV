// Waveform peaks + an editable waveform view (in/out points, fades, cursor, scrub, zoom).
(function () {
  const M = Model;

  // ---------- peaks ----------
  const PEAK_SR = 8000;          // decode at a low rate: plenty for a waveform, little memory
  const MAX_BUCKETS = 200000;

  function computePeaks(ab) {
    const duration = ab.duration;
    const rate = Math.min(100, MAX_BUCKETS / Math.max(duration, 0.001)); // buckets per second
    const n = Math.max(1, Math.ceil(duration * rate));
    const spb = ab.sampleRate / rate;
    const ch = [];
    for (let c = 0; c < Math.min(2, ab.numberOfChannels); c++) {
      const d = ab.getChannelData(c);
      const arr = new Int8Array(n * 2);
      for (let i = 0; i < n; i++) {
        const s0 = Math.floor(i * spb), s1 = Math.min(d.length, Math.floor((i + 1) * spb));
        let lo = 0, hi = 0;
        for (let s = s0; s < s1; s++) { const v = d[s]; if (v < lo) lo = v; else if (v > hi) hi = v; }
        arr[i * 2] = Math.max(-127, Math.round(lo * 127));
        arr[i * 2 + 1] = Math.min(127, Math.round(hi * 127));
      }
      ch.push(arr);
    }
    return { duration, rate, n, ch };
  }
  function toB64(arr) {
    const u = new Uint8Array(arr.buffer, arr.byteOffset, arr.byteLength);
    let s = '';
    for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode.apply(null, u.subarray(i, i + 0x8000));
    return btoa(s);
  }
  function fromB64(b64) {
    const s = atob(b64), u = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i);
    return new Int8Array(u.buffer);
  }

  const Peaks = {
    cache: new Map(), pending: new Map(),
    get(file) {
      if (this.cache.has(file)) return Promise.resolve(this.cache.get(file));
      if (this.pending.has(file)) return this.pending.get(file);
      const p = this.load(file).then(
        (pk) => { this.cache.set(file, pk); this.pending.delete(file); return pk; },
        (e) => { const err = { error: /decode/i.test(e.message) ? 'No audio track to draw' : e.message }; this.cache.set(file, err); this.pending.delete(file); return err; });
      this.pending.set(file, p);
      return p;
    },
    async load(file) {
      const cached = await sp.peaksGet(file);
      if (cached && cached.ch) return { ...cached, ch: cached.ch.map(fromB64) };
      // FFmpeg streams the audio and builds the waveform (same resolution, clip marks from the full
      // sample rate): no size limit, little memory, and the app never freezes decoding a long file.
      // The in-app decoder below is only a fallback (e.g. FFmpeg missing).
      if (await sp.mediaAvailable()) {
        const ff = await sp.peaksFFmpeg(file);
        if (!ff.error) return { ...ff, ch: ff.ch.map(fromB64) };
        if (/no audio/i.test(ff.error)) throw new Error(ff.error);
      }
      const res = await sp.readMedia(file);
      if (res.error) throw new Error(res.error);
      const bytes = res.data;
      const ctx = new OfflineAudioContext(1, 1, PEAK_SR);
      const ab = await ctx.decodeAudioData(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
      const pk = computePeaks(ab);
      sp.peaksPut(file, { ...pk, ch: pk.ch.map(toB64) });
      return pk;
    },
  };

  // ---------- view ----------
  const RULER = 18;
  const TICKS = [0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200];
  const viewMemory = new Map(); // cueId -> [viewStart, viewEnd], so zoom survives inspector re-renders
  let autoEdit = false;         // ✎ Gain mode (shared by the trim waveforms, survives re-renders)
  const PURPLE = '#b36bff';

  // Element builder for a given document (the pop-out cart window has its own).
  const maker = (doc) => (tag, props = {}, ...kids) => {
    const el = doc.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (v == null) continue;
      if (k === 'class') el.className = v;
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else el.setAttribute(k, v);
    }
    for (const kid of kids.flat()) if (kid != null) el.append(kid);
    return el;
  };

  class WaveformView {
    constructor(app, cue, { mode = 'time', doc = document } = {}) {
      this.app = app; this.cue = cue; this.mode = mode;
      this.win = doc.defaultView || window;
      const h = maker(doc);
      this.peaks = null; this.cursor = null; this.hoverX = null; this.drag = null;
      this.dirty = true; this.lastPlay = null;
      const tb = (label, title, fn, cls = '') => h('button', { class: 'wbtn ' + cls, title, onclick: fn }, label);
      this.info = h('span', { class: 'winfo' });
      // 'scrub' mode (Show / List pages): a jog/scrub bar with transport, no editing.
      this.scrub = mode === 'scrub';
      this.isVideo = cue.type === 'video';
      this.memKey = (this.scrub ? 's:' : '') + cue.id;
      // Frame stepping (video): one frame back / forward, the cue pauses on that frame (also , and . or ← → on the waveform).
      const frameBtns = () => this.isVideo ? [tb(Icon('stepBack', 13), 'One frame back (, or ← on the waveform)', () => this.stepFrame(-1)), tb(Icon('stepFwd', 13), 'One frame forward (. or → on the waveform)', () => this.stepFrame(1))] : [];
      this.toolbar = this.scrub ? h('div', { class: 'wtool' },
        this.playBtn = tb(Icon.label('start', 'Play', 13), 'Play / pause this cue (from the scrub position if it isn\'t playing)', () => this.playPause(), 'go'),
        tb(Icon('stop', 13), 'Stop', () => this.app.pb('stop', { id: this.cue.id })),
        tb(Icon('skipBack', 13), 'Back to the start (in-point)', () => this.jumpTo(this.inT)),
        ...frameBtns(),
        h('span', { class: 'wsep' }),
        tb('Last 30 s', 'Jump to 30 seconds before the end', () => this.jumpTo(this.outT - 30)),
        tb('Last 10 s', 'Jump to 10 seconds before the end', () => this.jumpTo(this.outT - 10)),
        h('span', { class: 'wsep' }),
        tb('Fit', 'Show the whole file (double-click)', () => this.fit()),
        this.info) : h('div', { class: 'wtool' },
        tb(Icon.label('start', 'Preview', 13), 'Play this cue from the cursor (or the in-point) without auto-continuing', () => this.preview(), 'go'),
        tb(Icon('pause', 13), 'Pause / resume', () => this.app.pb('togglePause', { id: this.cue.id })),
        tb(Icon('stop', 13), 'Stop', () => this.app.pb('stop', { id: this.cue.id })),
        ...frameBtns(),
        h('span', { class: 'wsep' }),
        tb('[ In', 'Set the in-point at the cursor / play position (I)', () => this.setIn()),
        tb('Out ]', 'Set the out-point at the cursor / play position (O)', () => this.setOut()),
        tb('Reset', 'Reset in/out points and fades', () => this.app.editMany([this.cue], { start: 0, end: 0, fadeIn: 0, fadeOut: 0 }) || this.touch()),
        h('span', { class: 'wsep' }),
        this.autoBtn = tb(Icon.label('pencil', 'Gain', 13), 'Edit the purple gain-automation line: click adds a point, drag moves it, right-click / Alt-click / double-click (or Delete) removes it', () => this.setAutoEdit(!autoEdit), 'auto'),
        tb('Clear gain', 'Remove all gain-automation points', () => { this.setPoints([]); }),
        h('span', { class: 'wsep' }),
        tb('−', 'Zoom out (mouse wheel)', () => this.zoom(1.6)),
        tb('+', 'Zoom in (mouse wheel)', () => this.zoom(1 / 1.6)),
        tb('Fit', 'Show the whole file (double-click)', () => this.fit()),
        tb('Zoom to trim', 'Zoom to the in/out region', () => this.zoomToRegion()),
        this.info);
      this.canvas = h('canvas', { tabindex: '0' });
      this.msg = h('div', { class: 'wmsg' }, 'Generating waveform…');
      this.wrap = h('div', { class: 'wcanvas' }, this.canvas, this.msg);
      this.el = h('div', { class: 'wave' }, this.toolbar, this.wrap);
      this.ctx = this.canvas.getContext('2d');
      this.bindEvents();
      if (this.autoBtn) this.autoBtn.classList.toggle('on', autoEdit);
      this.ro = new this.win.ResizeObserver(() => this.resize());
      this.ro.observe(this.wrap);
      if (cue.file) Peaks.get(cue.file).then(pk => this.setPeaks(pk)); else this.msg.textContent = 'No file';
    }

    setPeaks(pk) {
      if (pk.error) { this.msg.textContent = pk.error; this.peaks = null; }
      else {
        this.peaks = pk; this.msg.style.display = 'none';
        if (!this.cue.duration && pk.duration) { this.cue.duration = pk.duration; this.app.renderRow(this.cue); }
      }
      const mem = viewMemory.get(this.memKey);
      this.view = mem ? [...mem] : [0, this.dur];
      this.touch();
    }

    get dur() { return (this.peaks && this.peaks.duration) || this.cue.duration || 1; }
    get inT() { return Math.min(this.cue.start || 0, this.dur); }
    get outT() { const e = this.cue.end; return e > 0 && e < this.dur ? e : this.dur; }
    get W() { return this.wrap.clientWidth; }
    get H() { return this.wrap.clientHeight; }
    t2x(t) { const [a, b] = this.view; return (t - a) / (b - a) * this.W; }
    x2t(x) { const [a, b] = this.view; return a + x / this.W * (b - a); }
    touch() { this.dirty = true; }

    resize() {
      const dpr = this.win.devicePixelRatio || 1;
      this.canvas.width = Math.max(1, Math.round(this.W * dpr));
      this.canvas.height = Math.max(1, Math.round(this.H * dpr));
      this.canvas.style.width = this.W + 'px'; this.canvas.style.height = this.H + 'px';
      this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      this.touch(); this.draw();
    }

    setView(a, b) {
      const len = Math.max(0.05, Math.min(this.dur, b - a));
      a = Math.max(0, Math.min(this.dur - len, a));
      this.view = [a, a + len];
      viewMemory.set(this.memKey, this.view);
      this.touch();
    }
    zoom(f, centerT) {
      if (!this.view) return;
      const [a, b] = this.view;
      const c = centerT != null ? centerT : (a + b) / 2;
      this.setView(c - (c - a) * f, c + (b - c) * f);
    }
    fit() { if (this.view) this.setView(0, this.dur); }
    zoomToRegion() { const pad = (this.outT - this.inT) * 0.05; this.setView(this.inT - pad, this.outT + pad); }

    playPos() { return Engine.fileAt(this.app.rs.get(this.cue.id), performance.now() / 1000); }
    // In / out points on video snap to the start of the frame on screen.
    markTime() { const p = this.playPos(); /* live position, interpolated from the last snapshot */ const t = p != null ? p : this.cursor; return t != null && this.isVideo ? Math.floor(t * this.fps + 1e-3) / this.fps : t; }

    // ---------- frames (video) ----------
    get fps() {
      const info = this.app.media && this.app.media.info.get(this.cue.file);
      if (!info && this.app.media && !this.probing) { this.probing = true; this.app.media.probe(this.cue.file); }
      return (info && info.video && info.video.fps) || 30;
    }
    timecode(t) {
      const fps = this.fps, n = Math.round(fps), f = Math.floor(t * fps + 1e-3);
      const sec = Math.floor(f / fps + 1e-6), ff = Math.max(0, f - Math.round(sec * fps));
      const two = (x) => String(x).padStart(2, '0');
      return `${two(Math.floor(sec / 3600))}:${two(Math.floor(sec / 60) % 60)}:${two(sec % 60)}:${two(Math.min(n - 1, ff))}`;
    }
    stepFrame(n) {
      const fps = this.fps, p = this.playPos(), base = p != null ? p : (this.cursor != null ? this.cursor : this.inT);
      const t = Math.max(0, Math.min(this.dur - 0.5 / fps, (Math.floor(base * fps + 1e-3) + n + 0.5) / fps)); // middle of the frame: always lands on it
      this.app.pb('stepTo', { id: this.cue.id, t });
      this.cursor = t;
      this.touch();
    }
    setIn() { const t = this.markTime(); if (t != null) this.edit('start', t); }
    setOut() { const t = this.markTime(); if (t != null) this.edit('end', t); }
    preview() {
      const start = this.cursor != null && this.cursor < this.outT ? this.cursor : this.inT;
      this.app.pb('fire', { id: this.cue.id, opts: { startAt: start, noContinue: true, restart: true, preview: true } });
    }

    // Scrub-mode transport.
    playPause() {
      this.app.pb('playPause', { id: this.cue.id, startAt: this.cursor != null && this.cursor < this.outT ? this.cursor : undefined });
    }
    jumpTo(t) {
      t = Math.max(this.inT, Math.min(this.outT - 0.05, t));
      this.cursor = t;
      this.app.pb('seekOrFire', { id: this.cue.id, t });
      this.touch();
    }
    // Jog: the cue follows the pointer. A cue that isn't running is loaded paused at that spot
    // (video shows the frame on its output); Play continues from there.
    jog(t) {
      t = Math.max(0, Math.min(this.dur - 0.02, t));
      this.cursor = t;
      this.app.pb('seekOrFire', { id: this.cue.id, t, opts: { startPaused: true, noContinue: true, jog: true } });
      this.touch();
    }

    edit(what, t) {
      const c = this.cue, min = 0.05;
      t = Math.max(0, Math.min(this.dur, t));
      if (what === 'start') this.app.editMany([c], { start: Math.min(t, this.outT - min) });
      else if (what === 'end') { const e = Math.max(t, this.inT + min); this.app.editMany([c], { end: e >= this.dur - 0.01 ? 0 : e }); }
      else if (what === 'fadeIn') this.app.editMany([c], { fadeIn: Math.max(0, Math.min(this.outT - this.inT, t - this.inT)) });
      else if (what === 'fadeOut') this.app.editMany([c], { fadeOut: Math.max(0, Math.min(this.outT - this.inT, this.outT - t)) });
      this.touch();
    }

    // ---------- gain automation (purple line) ----------
    setAutoEdit(on) {
      autoEdit = on;
      if (this.autoBtn) this.autoBtn.classList.toggle('on', on);
      this.touch();
    }
    get points() { return this.cue.gainAuto || []; }
    setPoints(pts) {
      pts = pts.map(p => ({ t: Math.round(p.t * 1000) / 1000, db: Math.round(p.db * 10) / 10 })).sort((a, b) => a.t - b.t);
      this.app.editMany([this.cue], pts.length && !this.cue.gainAutoOn ? { gainAuto: pts, gainAutoOn: true } : { gainAuto: pts });
      this.touch();
    }
    // dB ↔ y over the lanes: +12 dB at the top, −60 dB (silence) at the bottom.
    db2y(db) { const top = RULER + 6, bot = this.H - 6; return top + (1 - (Math.max(-60, Math.min(12, db)) + 60) / 72) * (bot - top); }
    y2db(y) { const top = RULER + 6, bot = this.H - 6; return Math.max(-60, Math.min(12, (1 - (y - top) / (bot - top)) * 72 - 60)); }
    pointAt(x, y) {
      const pts = this.points;
      for (let i = 0; i < pts.length; i++) if (Math.abs(this.t2x(pts[i].t) - x) <= 7 && Math.abs(this.db2y(pts[i].db) - y) <= 7) return i;
      return -1;
    }
    removePoint(i) { const pts = [...this.points]; pts.splice(i, 1); this.selPt = null; this.setPoints(pts); }

    hit(x, y) {
      if (this.scrub) return y < RULER - 2 && this.view && (this.view[1] - this.view[0]) < this.dur - 0.01 ? 'pan' : 'seek';
      if (autoEdit && y >= RULER) { const i = this.pointAt(x, y); return i >= 0 ? 'apt:' + i : 'aadd'; }
      const near = (t) => Math.abs(this.t2x(t) - x) <= 6;
      if (y < RULER + 16) {
        if (near(this.inT + (this.cue.fadeIn || 0)) && y >= RULER) return 'fadeIn';
        if (near(this.outT - (this.cue.fadeOut || 0)) && y >= RULER) return 'fadeOut';
      }
      if (near(this.inT)) return 'start';
      if (near(this.outT)) return 'end';
      if (y < RULER) return 'pan';
      return 'seek';
    }

    bindEvents() {
      const cv = this.canvas;
      const pos = (e) => { const r = cv.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
      cv.addEventListener('contextmenu', (e) => e.preventDefault());
      cv.addEventListener('pointerdown', (e) => {
        if (!this.view) return;
        const [x, y] = pos(e);
        let kind = this.hit(x, y);
        // Automation: right-click or Alt-click a point removes it.
        if (kind.startsWith('apt:') && (e.button === 2 || e.altKey)) { this.removePoint(+kind.slice(4)); return; }
        if (e.button !== 0) return;
        cv.focus();
        cv.setPointerCapture(e.pointerId);
        if (kind === 'aadd') {
          const pts = [...this.points, { t: Math.max(0, Math.min(this.dur, this.x2t(x))), db: this.y2db(y) }].sort((a, b) => a.t - b.t);
          this.setPoints(pts);
          const i = this.pointAt(x, y);
          kind = i >= 0 ? 'apt:' + i : 'none';
        }
        if (kind.startsWith('apt:')) this.selPt = +kind.slice(4);
        this.drag = { kind, x0: x, view0: [...this.view] };
        if (kind === 'seek') { if (this.scrub) this.jog(this.x2t(x)); else this.scrubTo(this.x2t(x)); }
      });
      cv.addEventListener('pointermove', (e) => {
        if (!this.view) return;
        const [x, y] = pos(e);
        this.hoverX = x; this.touch();
        const d = this.drag;
        if (!d) {
          const k = this.hit(x, y);
          cv.style.cursor = k.startsWith('apt:') ? 'move' : k === 'aadd' ? 'copy' : k === 'start' || k === 'end' || k === 'fadeIn' || k === 'fadeOut' ? 'ew-resize' : k === 'pan' ? 'grab' : 'text';
          return;
        }
        const t = this.x2t(x);
        if (d.kind.startsWith('apt:')) {
          // Drag a point: time stays between its neighbours.
          const i = +d.kind.slice(4), pts = this.points.map(p => ({ ...p }));
          if (!pts[i]) return;
          const lo = i > 0 ? pts[i - 1].t + 0.01 : 0, hi = i < pts.length - 1 ? pts[i + 1].t - 0.01 : this.dur;
          pts[i] = { t: Math.round(Math.max(lo, Math.min(hi, t)) * 1000) / 1000, db: Math.round(this.y2db(y) * 10) / 10 };
          this.app.editMany([this.cue], { gainAuto: pts });
          this.touch();
          return;
        }
        if (d.kind === 'none') return;
        if (d.kind === 'pan') {
          const dt = (x - d.x0) / this.W * (d.view0[1] - d.view0[0]);
          this.setView(d.view0[0] - dt, d.view0[1] - dt);
        } else if (d.kind === 'seek') { if (this.scrub) this.jog(t); else this.scrubTo(t); }
        else this.edit(d.kind, t);
      });
      const end = () => { this.drag = null; };
      cv.addEventListener('pointerup', end);
      cv.addEventListener('pointercancel', end);
      cv.addEventListener('pointerleave', () => { this.hoverX = null; this.touch(); });
      cv.addEventListener('dblclick', (e) => {
        const [x, y] = pos(e);
        const i = autoEdit && !this.scrub ? this.pointAt(x, y) : -1;
        if (i >= 0) this.removePoint(i); else if (!autoEdit) this.fit();
      });
      cv.addEventListener('wheel', (e) => {
        if (!this.view) return;
        e.preventDefault();
        const [x] = pos(e);
        if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
          const dt = (e.deltaX || e.deltaY) / this.W * (this.view[1] - this.view[0]);
          this.setView(this.view[0] + dt, this.view[1] + dt);
        } else this.zoom(Math.exp(e.deltaY * 0.0015), this.x2t(x));
      }, { passive: false });
      cv.addEventListener('keydown', (e) => {
        const k = e.key.toLowerCase();
        if (k === 'i') { e.stopPropagation(); this.setIn(); }
        else if (k === 'o') { e.stopPropagation(); this.setOut(); }
        else if (k === 'f') { e.stopPropagation(); this.fit(); }
        else if (this.isVideo && (k === ',' || k === 'arrowleft')) { e.stopPropagation(); e.preventDefault(); this.stepFrame(-1); }
        else if (this.isVideo && (k === '.' || k === 'arrowright')) { e.stopPropagation(); e.preventDefault(); this.stepFrame(1); }
        else if ((k === 'delete' || k === 'backspace') && this.selPt != null && this.points[this.selPt]) { e.stopPropagation(); e.preventDefault(); this.removePoint(this.selPt); }
      });
    }

    scrubTo(t) {
      this.cursor = Math.max(0, Math.min(this.dur, t));
      this.app.pb('seekTo', { id: this.cue.id, t: this.cursor });
      this.touch();
    }

    // Called every animation frame by the inspector.
    tick() {
      const p = this.playPos();
      if (p !== this.lastPlay) { this.lastPlay = p; this.dirty = true; }
      const run = this.app.rs.get(this.cue.id), st = run ? run.state : '';
      if (st !== this.lastState) { this.lastState = st; this.dirty = true; }
      // Edits made elsewhere (other waveform, inspector) replace the cue's arrays/values: redraw.
      const sig = `${this.cue.gainAutoOn}|${this.cue.start}|${this.cue.end}|${this.cue.fadeIn}|${this.cue.fadeOut}|${this.cue.trimDb}`;
      if (this.cue.gainAuto !== this.lastAuto || sig !== this.lastSig) { this.lastAuto = this.cue.gainAuto; this.lastSig = sig; this.dirty = true; }
      if (this.dirty) this.draw();
    }

    draw() {
      this.dirty = false;
      const ctx = this.ctx, W = this.W, H = this.H, c = this.cue;
      ctx.clearRect(0, 0, W, H);
      ctx.fillStyle = '#0e1015'; ctx.fillRect(0, 0, W, H);
      if (!this.view || W < 2) return;
      const [a, b] = this.view;
      const pxPerSec = W / (b - a);

      // ruler
      ctx.fillStyle = '#181b22'; ctx.fillRect(0, 0, W, RULER);
      const step = TICKS.find(s => s * pxPerSec >= 70) || 1800;
      ctx.font = "10px 'FP Mono', Consolas, monospace"; ctx.textBaseline = 'middle';
      for (let t = Math.ceil(a / step) * step; t <= b; t += step) {
        const x = Math.round(this.t2x(t)) + 0.5;
        ctx.strokeStyle = '#3a404c'; ctx.beginPath(); ctx.moveTo(x, RULER - 6); ctx.lineTo(x, H); ctx.stroke();
        ctx.fillStyle = '#8b919d';
        ctx.fillText(step < 1 ? M.fmtTime(t).replace(/^00:/, '') : M.fmtTime(t, false), x + 3, RULER / 2);
      }
      ctx.strokeStyle = '#2e333d'; ctx.beginPath(); ctx.moveTo(0, RULER + 0.5); ctx.lineTo(W, RULER + 0.5); ctx.stroke();

      // waveform lanes
      const pk = this.peaks;
      const xIn = this.t2x(this.inT), xOut = this.t2x(this.outT);
      if (pk) {
        const lanes = pk.ch.length, laneH = (H - RULER) / lanes;
        const gain = Math.pow(10, (c.trimDb || 0) / 20);
        for (let l = 0; l < lanes; l++) {
          const arr = pk.ch[l], mid = RULER + laneH * l + laneH / 2, amp = laneH / 2 - 2;
          ctx.strokeStyle = '#232833'; ctx.beginPath(); ctx.moveTo(0, mid + 0.5); ctx.lineTo(W, mid + 0.5); ctx.stroke();
          for (let x = 0; x < W; x++) {
            const t0 = a + x / pxPerSec, t1 = t0 + 1 / pxPerSec;
            let b0 = Math.floor(t0 * pk.rate), b1 = Math.max(b0 + 1, Math.ceil(t1 * pk.rate));
            if (b1 <= 0 || b0 >= pk.n) continue;
            b0 = Math.max(0, b0); b1 = Math.min(pk.n, b1);
            let lo = 0, hi = 0;
            for (let i = b0; i < b1; i++) { const mn = arr[i * 2], mx = arr[i * 2 + 1]; if (mn < lo) lo = mn; if (mx > hi) hi = mx; }
            const vlo = lo / 127 * gain, vhi = hi / 127 * gain;
            const inside = x >= xIn && x <= xOut;
            ctx.fillStyle = Math.max(-vlo, vhi) >= 0.99 ? '#e5484d' : inside ? '#4f9dff' : '#3a4352';
            const y0 = mid - Math.min(1, vhi) * amp, y1 = mid - Math.max(-1, vlo) * amp;
            ctx.fillRect(x, y0, 1, Math.max(1, y1 - y0));
          }
        }
      }

      // dim outside the in/out region
      ctx.fillStyle = 'rgba(0,0,0,0.45)';
      if (xIn > 0) ctx.fillRect(0, RULER, Math.min(W, xIn), H - RULER);
      if (xOut < W) ctx.fillRect(Math.max(0, xOut), RULER, W - Math.max(0, xOut), H - RULER);

      if (this.scrub) { this.drawScrub(); return; }
      // fades
      const fi = c.fadeIn || 0, fo = c.fadeOut || 0, top = RULER + 4, bot = H - 2;
      ctx.strokeStyle = '#f0b429'; ctx.lineWidth = 1.5;
      ctx.beginPath(); ctx.moveTo(xIn, bot); ctx.lineTo(this.t2x(this.inT + fi), top); ctx.lineTo(this.t2x(this.outT - fo), top); ctx.lineTo(xOut, bot); ctx.stroke();
      ctx.lineWidth = 1;
      ctx.fillStyle = '#f0b429';
      for (const t of [this.inT + fi, this.outT - fo]) { const x = this.t2x(t); ctx.fillRect(x - 4, top - 2, 8, 8); }

      this.drawAuto(autoEdit);

      // in / out handles
      const handle = (x, color, label, left) => {
        ctx.fillStyle = color; ctx.fillRect(Math.round(x) - 1, RULER, 2, H - RULER);
        ctx.beginPath();
        if (left) { ctx.moveTo(x, 0); ctx.lineTo(x + 12, 0); ctx.lineTo(x + 12, RULER - 4); ctx.lineTo(x, RULER); }
        else { ctx.moveTo(x, 0); ctx.lineTo(x - 12, 0); ctx.lineTo(x - 12, RULER - 4); ctx.lineTo(x, RULER); }
        ctx.fill();
        ctx.fillStyle = '#000'; ctx.font = "600 10px 'FP Sans', 'Segoe UI', sans-serif"; ctx.fillText(label, left ? x + 3 : x - 10, RULER / 2 - 1);
      };
      handle(xIn, '#2ecc71', 'I', true);
      handle(xOut, '#e5484d', 'O', false);

      // cursor (set by clicking)
      if (this.cursor != null) {
        const x = Math.round(this.t2x(this.cursor)) + 0.5;
        ctx.strokeStyle = '#ffffff'; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(x, RULER); ctx.lineTo(x, H); ctx.stroke(); ctx.setLineDash([]);
      }
      // live play position
      const p = this.lastPlay;
      if (p != null) {
        const x = Math.round(this.t2x(p)) + 0.5;
        ctx.strokeStyle = '#ffe14d'; ctx.lineWidth = 2; ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, H); ctx.stroke(); ctx.lineWidth = 1;
      }
      // hover time
      if (this.hoverX != null && !this.drag) {
        const x = Math.round(this.hoverX) + 0.5;
        ctx.strokeStyle = 'rgba(255,255,255,.25)'; ctx.beginPath(); ctx.moveTo(x, RULER); ctx.lineTo(x, H); ctx.stroke();
        const label = M.fmtTime(this.x2t(this.hoverX));
        ctx.font = "11px 'FP Mono', Consolas, monospace";
        const tw = ctx.measureText(label).width + 8, lx = Math.min(W - tw, x + 4);
        ctx.fillStyle = 'rgba(20,22,28,.9)'; ctx.fillRect(lx, RULER + 2, tw, 16);
        ctx.fillStyle = '#e6e8ec'; ctx.fillText(label, lx + 4, RULER + 10);
      }

      const len = (this.outT - this.inT) / (c.rate || 1);
      this.info.textContent = `In ${M.fmtTime(this.inT)} · Out ${M.fmtTime(this.outT)} · Length ${M.fmtTime(len)}` +
        (p != null ? ` · Playing ${M.fmtTime(p)}` : this.cursor != null ? ` · Cursor ${M.fmtTime(this.cursor)}` : '') +
        (this.isVideo && (p != null || this.cursor != null) ? ` · ${this.timecode(p != null ? p : this.cursor)}` : '');
    }

    // Purple gain-automation line (dimmed when "Gain auto" is off); points + guides while editing.
    drawAuto(edit) {
      const ctx = this.ctx, W = this.W, c = this.cue, pts = this.points;
      if (!pts.length && !edit) return;
      ctx.save();
      if (edit) {
        ctx.strokeStyle = 'rgba(179,107,255,.25)'; ctx.setLineDash([2, 4]);
        const y0 = this.db2y(0); ctx.beginPath(); ctx.moveTo(0, y0); ctx.lineTo(W, y0); ctx.stroke();
        ctx.setLineDash([]); ctx.fillStyle = 'rgba(179,107,255,.7)'; ctx.font = "10px 'FP Mono', Consolas, monospace"; ctx.fillText('0 dB', 4, y0 - 6);
      }
      if (!pts.length) {
        const y = this.db2y(c.volume || 0);
        ctx.strokeStyle = PURPLE; ctx.setLineDash([6, 4]); ctx.lineWidth = 2;
        ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke(); ctx.setLineDash([]);
        ctx.fillStyle = PURPLE; ctx.font = '12px Segoe UI'; ctx.fillText('Click to add gain points', 10, y - 8);
        ctx.restore(); return;
      }
      ctx.strokeStyle = c.gainAutoOn ? PURPLE : 'rgba(179,107,255,.4)'; ctx.lineWidth = 2;
      ctx.beginPath(); ctx.moveTo(0, this.db2y(pts[0].db));
      for (const p of pts) ctx.lineTo(this.t2x(p.t), this.db2y(p.db));
      ctx.lineTo(W, this.db2y(pts[pts.length - 1].db)); ctx.stroke();
      if (edit) {
        pts.forEach((p, i) => {
          const x = this.t2x(p.t), y = this.db2y(p.db);
          ctx.beginPath(); ctx.arc(x, y, i === this.selPt ? 6 : 4.5, 0, Math.PI * 2);
          ctx.fillStyle = i === this.selPt ? '#fff' : PURPLE; ctx.fill();
          ctx.lineWidth = 1.5; ctx.strokeStyle = '#2a1640'; ctx.stroke();
        });
        const sp = this.selPt != null && pts[this.selPt];
        if (sp) { ctx.fillStyle = '#fff'; ctx.font = "11px 'FP Mono', Consolas, monospace"; ctx.fillText(`${sp.db > 0 ? '+' : ''}${sp.db.toFixed(1)} dB @ ${M.fmtTime(sp.t)}`, Math.min(W - 150, this.t2x(sp.t) + 8), this.db2y(sp.db) - 8); }
      }
      ctx.restore();
    }

    // Scrub mode overlay: played region, play position, cursor, hover time, elapsed / remaining.
    drawScrub() {
      const ctx = this.ctx, W = this.W, H = this.H, c = this.cue;
      if (c.gainAutoOn) this.drawAuto(false);
      const run = this.app.rs.get(c.id);
      const p = this.lastPlay;
      const xIn = this.t2x(this.inT);
      if (p != null) {
        const x = this.t2x(p);
        ctx.fillStyle = 'rgba(39, 208, 107, 0.12)';
        ctx.fillRect(Math.max(0, xIn), RULER, Math.max(0, x - Math.max(0, xIn)), H - RULER);
        ctx.strokeStyle = run && run.state === 'paused' ? '#f0b429' : '#ffe14d';
        ctx.lineWidth = 3; ctx.beginPath(); ctx.moveTo(Math.round(x) + 0.5, 0); ctx.lineTo(Math.round(x) + 0.5, H); ctx.stroke(); ctx.lineWidth = 1;
        ctx.fillStyle = ctx.strokeStyle; ctx.beginPath(); ctx.moveTo(x - 6, 0); ctx.lineTo(x + 6, 0); ctx.lineTo(x, 8); ctx.fill();
      } else if (this.cursor != null) {
        const x = Math.round(this.t2x(this.cursor)) + 0.5;
        ctx.strokeStyle = '#ffffff'; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(x, RULER); ctx.lineTo(x, H); ctx.stroke(); ctx.setLineDash([]);
      }
      if (this.hoverX != null && !this.drag) {
        const x = Math.round(this.hoverX) + 0.5;
        ctx.strokeStyle = 'rgba(255,255,255,.3)'; ctx.beginPath(); ctx.moveTo(x, RULER); ctx.lineTo(x, H); ctx.stroke();
        const label = M.fmtTime(this.x2t(this.hoverX));
        ctx.font = "11px 'FP Mono', Consolas, monospace";
        const tw = ctx.measureText(label).width + 8, lx = Math.min(W - tw, x + 4);
        ctx.fillStyle = 'rgba(20,22,28,.9)'; ctx.fillRect(lx, RULER + 2, tw, 16);
        ctx.fillStyle = '#e6e8ec'; ctx.fillText(label, lx + 4, RULER + 10);
      }
      const pos = p != null ? p : (this.cursor != null ? this.cursor : this.inT);
      const len = this.outT - this.inT;
      const el = Math.max(0, pos - this.inT), rem = Math.max(0, this.outT - pos);
      this.info.textContent = `${run ? (run.state === 'paused' ? 'PAUSED  ' : 'PLAY  ') : ''}${M.fmtTime(el)} / ${M.fmtTime(len)}   −${M.fmtTime(rem)}${this.isVideo ? `   ${this.timecode(pos)}` : ''}`;
      if (this.playBtn) { const pl = run && run.state === 'running'; if (this.playBtn.dataset.s !== String(pl)) { this.playBtn.dataset.s = String(pl); this.playBtn.replaceChildren(Icon.label(pl ? 'pause' : 'start', pl ? 'Pause' : 'Play', 13)); } }
    }

    destroy() { this.ro.disconnect(); }
  }

  window.Peaks = Peaks;
  window.WaveformView = WaveformView;
})();
