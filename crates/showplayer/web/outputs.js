// Video output windows. Each output is a child window opened from this renderer, so the
// engine creates and drives <video>/<img>/text layers in it directly.
//
// Per output (all optional, all free when unused):
//   bg      default background shown behind everything: black, a colour or an image
//   pattern test pattern overlay (drawn once on a canvas; removed when off)
//   pin     corner pin / keystone: one CSS matrix3d on the stage (no transform at all when off)
// Global: video black (fades every output to black, audio keeps running).
(function () {
  const OUTPUT_HTML = `<!doctype html><html><head><meta charset="utf-8"><title>Output</title>
<style>
  html,body{margin:0;height:100%;background:#000;overflow:hidden;cursor:none;user-select:none}
  #scaler{position:absolute;inset:0;transform-origin:0 0}
  #stage{position:absolute;inset:0;overflow:hidden;background:#000;transform-origin:0 0}
  #bg{position:absolute;inset:0;background:#000 center/contain no-repeat;z-index:0}
  .layer{position:absolute;inset:0;display:flex;align-items:center;justify-content:center;transform-origin:50% 50%;will-change:opacity,transform;box-sizing:border-box}
  .layer video,.layer img{position:absolute;inset:0;width:100%;height:100%;display:block}
  .layer .txt{white-space:pre-wrap;line-height:1.15;padding:.2em .4em;border-radius:.1em;paint-order:stroke fill}
  #pattern{position:absolute;inset:0;width:100%;height:100%;z-index:100000;display:block}
  #black{position:absolute;inset:0;background:#000;opacity:0;pointer-events:none;z-index:100001;transition:opacity .5s linear}
  #pinui{position:absolute;inset:0;z-index:100003;display:none;cursor:default}
  #pinui svg{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
  #pinui .h{position:absolute;width:30px;height:30px;margin:-15px 0 0 -15px;border:2px solid #ffd400;border-radius:50%;
    background:rgba(255,212,0,.25);cursor:move;box-sizing:border-box}
  #pinui .h:hover{background:rgba(255,212,0,.6)}
  #pinui .tip{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);font:600 15px 'Segoe UI',sans-serif;color:#000;
    background:#ffd400;padding:8px 14px;border-radius:6px;text-align:center;pointer-events:none}
  #ident{position:absolute;inset:0;display:none;align-items:center;justify-content:center;flex-direction:column;
    font:600 6vh 'Segoe UI',sans-serif;color:#fff;background:repeating-linear-gradient(45deg,#1b2a4a 0 40px,#14203a 40px 80px);z-index:100002}
  #ident small{font-size:3vh;opacity:.75;margin-top:1vh}
</style></head><body><div id="scaler"><div id="stage"><div id="bg"></div></div></div><div id="black"></div><div id="pinui"></div><div id="ident"></div></body></html>`;

  const PATTERNS = { '': 'Off', bars: 'Colour bars', grid: 'Alignment grid', ramp: 'Grey ramp', ident: 'Name & resolution',
    white: 'White', black: 'Black', red: 'Red', green: 'Green', blue: 'Blue' };
  const DEFAULT_PIN = [[0, 0], [1, 0], [1, 1], [0, 1]]; // TL, TR, BR, BL as fractions of the window

  // Homography from the window rectangle to the 4 pinned corners, as a CSS matrix3d (origin 0 0).
  function pinMatrix(W, H, pts) {
    const src = [[0, 0], [W, 0], [W, H], [0, H]];
    const dst = pts.map(([x, y]) => [x * W, y * H]);
    const A = [], b = [];
    for (let i = 0; i < 4; i++) {
      const [x, y] = src[i], [u, v] = dst[i];
      A.push([x, y, 1, 0, 0, 0, -u * x, -u * y]); b.push(u);
      A.push([0, 0, 0, x, y, 1, -v * x, -v * y]); b.push(v);
    }
    // Gaussian elimination (8×8).
    for (let c = 0; c < 8; c++) {
      let p = c; for (let r = c + 1; r < 8; r++) if (Math.abs(A[r][c]) > Math.abs(A[p][c])) p = r;
      [A[c], A[p]] = [A[p], A[c]]; [b[c], b[p]] = [b[p], b[c]];
      if (Math.abs(A[c][c]) < 1e-12) return null;
      for (let r = 0; r < 8; r++) {
        if (r === c) continue;
        const f = A[r][c] / A[c][c];
        for (let k = c; k < 8; k++) A[r][k] -= f * A[c][k];
        b[r] -= f * b[c];
      }
    }
    const h = b.map((v, i) => v / A[i][i]);
    return `matrix3d(${h[0]},${h[3]},0,${h[6]},${h[1]},${h[4]},0,${h[7]},0,0,1,0,${h[2]},${h[5]},0,1)`;
  }
  const isDefaultPin = (pts) => !pts || pts.every((p, i) => Math.abs(p[0] - DEFAULT_PIN[i][0]) < 1e-4 && Math.abs(p[1] - DEFAULT_PIN[i][1]) < 1e-4);

  function drawPattern(cv, kind, def, win) {
    const dpr = win.devicePixelRatio || 1;
    const W = Math.max(1, Math.round(win.innerWidth * dpr)), H = Math.max(1, Math.round(win.innerHeight * dpr));
    cv.width = W; cv.height = H;
    const g = cv.getContext('2d');
    const solid = { white: '#fff', black: '#000', red: '#f00', green: '#0f0', blue: '#00f' };
    if (solid[kind]) { g.fillStyle = solid[kind]; g.fillRect(0, 0, W, H); return; }
    if (kind === 'bars') {
      const top = ['#bfbfbf', '#bfbf00', '#00bfbf', '#00bf00', '#bf00bf', '#bf0000', '#0000bf'];
      const mid = ['#0000bf', '#131313', '#bf00bf', '#131313', '#00bfbf', '#131313', '#bfbfbf'];
      const bw = W / 7;
      top.forEach((c, i) => { g.fillStyle = c; g.fillRect(Math.round(i * bw), 0, Math.ceil(bw), H * 0.67); });
      mid.forEach((c, i) => { g.fillStyle = c; g.fillRect(Math.round(i * bw), H * 0.67, Math.ceil(bw), H * 0.08); });
      const low = [['#00214c', 1.25], ['#ffffff', 1.25], ['#32006a', 1.25], ['#131313', 1.25], ['#090909', 1 / 3], ['#131313', 1 / 3], ['#1d1d1d', 1 / 3], ['#131313', 1]];
      let x = 0; low.forEach(([c, w]) => { g.fillStyle = c; g.fillRect(Math.round(x), H * 0.75, Math.ceil(w * bw), H * 0.25); x += w * bw; });
    } else if (kind === 'ramp') {
      const steps = 11;
      for (let i = 0; i < steps; i++) { const v = Math.round(i / (steps - 1) * 255); g.fillStyle = `rgb(${v},${v},${v})`; g.fillRect(Math.round(i * W / steps), 0, Math.ceil(W / steps), H / 2); }
      const grad = g.createLinearGradient(0, 0, W, 0); grad.addColorStop(0, '#000'); grad.addColorStop(1, '#fff');
      g.fillStyle = grad; g.fillRect(0, H / 2, W, H / 2);
    } else if (kind === 'grid' || kind === 'ident') {
      g.fillStyle = '#000'; g.fillRect(0, 0, W, H);
      if (kind === 'grid') {
        const step = Math.round(Math.min(W, H) / 12);
        g.strokeStyle = '#5a5a5a'; g.lineWidth = Math.max(1, dpr);
        g.beginPath();
        for (let x = W / 2 % step; x <= W; x += step) { g.moveTo(Math.round(x) + 0.5, 0); g.lineTo(Math.round(x) + 0.5, H); }
        for (let y = H / 2 % step; y <= H; y += step) { g.moveTo(0, Math.round(y) + 0.5); g.lineTo(W, Math.round(y) + 0.5); }
        g.stroke();
        g.strokeStyle = '#fff'; g.lineWidth = 2 * dpr;
        g.strokeRect(dpr, dpr, W - 2 * dpr, H - 2 * dpr);
        g.beginPath(); g.moveTo(0, 0); g.lineTo(W, H); g.moveTo(W, 0); g.lineTo(0, H); g.stroke();
        g.beginPath(); g.arc(W / 2, H / 2, Math.min(W, H) * 0.45, 0, Math.PI * 2); g.stroke();
        g.strokeStyle = '#ffd400';
        g.strokeRect(W * 0.05, H * 0.05, W * 0.9, H * 0.9); // 90 % safe area
        g.beginPath(); g.moveTo(W / 2 - 30 * dpr, H / 2); g.lineTo(W / 2 + 30 * dpr, H / 2); g.moveTo(W / 2, H / 2 - 30 * dpr); g.lineTo(W / 2, H / 2 + 30 * dpr); g.stroke();
      }
      g.fillStyle = '#fff'; g.textAlign = 'center'; g.textBaseline = 'middle';
      g.font = `600 ${Math.round(H * (kind === 'ident' ? 0.09 : 0.045))}px 'Segoe UI', sans-serif`;
      g.fillText(def.name, W / 2, H / 2 - H * (kind === 'ident' ? 0.06 : 0.1));
      g.font = `${Math.round(H * (kind === 'ident' ? 0.045 : 0.03))}px 'Segoe UI', sans-serif`;
      g.fillText(`${win.innerWidth} × ${win.innerHeight}${dpr !== 1 ? ` (×${dpr})` : ''}`, W / 2, H / 2 + H * (kind === 'ident' ? 0.04 : 0.1));
    }
  }

  class OutputManager {
    // HOST interface (no window.app access): show.settings.outputs (defs), engine-side onOutputClosed(id),
    // renderOutputsBadge(), renderBlack(), onKeyDown(KeyboardEvent), markDirty(), pinChanged()? (optional).
    constructor(host) {
      this.host = host;
      this.wins = new Map(); // outputId -> { win, doc, stage }
      this.black = false;    // video black (all outputs)
      this.patterns = {};    // outputId -> pattern kind (runtime only, never saved)
      this.pinEditing = null;
      sp.on('output:closed', (frameName) => {
        if (!frameName.startsWith('out:')) return;
        const id = frameName.replace(/^out:/, '');
        this.wins.delete(id);
        if (this.pinEditing === id) this.pinEditing = null;
        this.host.onOutputClosed(id);
        this.host.renderOutputsBadge();
      });
    }
    def(id) {
      const outs = this.host.show.settings.outputs;
      return outs.find(o => o.id === id) || outs[0];
    }
    isOpen(id) { const o = this.wins.get(id); return !!(o && !o.win.closed); }
    get(id) { const def = this.def(id); return def && this.isOpen(def.id) ? this.wins.get(def.id) : null; }
    ensure(id) {
      const def = this.def(id);
      if (!def) return null;
      id = def.id;
      let o = this.wins.get(id);
      if (o && !o.win.closed) return o;
      const win = window.open('', 'out:' + id, 'popup,width=960,height=540');
      if (!win) return null;
      win.document.open();
      win.document.write(OUTPUT_HTML);
      win.document.close();
      win.document.title = `StageBay Media Server – ${def.name}`;
      const d = win.document;
      o = { id, win, doc: d, scaler: d.getElementById('scaler'), stage: d.getElementById('stage'), bg: d.getElementById('bg'), blackEl: d.getElementById('black'), pinui: d.getElementById('pinui') };
      this.wins.set(id, o);
      win.addEventListener('keydown', (e) => this.host.onKeyDown(e));
      // Only resize work: re-fit the corner pin / redraw a test pattern (nothing runs while idle).
      win.addEventListener('resize', () => { this.applyRes(id); this.applyPin(id); if (this.patterns[id]) this.applyPattern(id); });
      o.placed = this.place(id);
      this.applyLook(id);
      this.host.renderOutputsBadge();
      return o;
    }
    place(id, keepIfMissing = false) {
      const def = this.def(id);
      if (!def || !this.isOpen(def.id)) return;
      return sp.placeOutput({ frameName: 'out:' + def.id, mode: def.mode, displayId: def.displayId, keepIfMissing, title: `StageBay Media Server – ${def.name}` });
    }
    async openAll() {
      const ps = this.host.show.settings.outputs.map(d => { const o = this.ensure(d.id); return o && o.placed; });
      await Promise.all(ps.map(p => Promise.resolve(p).catch(() => {})));
      if (sp.outputsRestored) sp.outputsRestored(); // main removes its black crash covers
    }
    closeAll() { for (const id of [...this.wins.keys()]) this.close(id); }
    close(id) { const o = this.wins.get(id); if (o && !o.win.closed) o.win.close(); this.wins.delete(id); this.host.onOutputClosed(id); this.host.renderOutputsBadge(); }
    identify() {
      this.host.show.settings.outputs.forEach(def => {
        const o = this.ensure(def.id);
        if (!o) return;
        const el = o.doc.getElementById('ident');
        el.innerHTML = '';
        const t = o.doc.createElement('div'); t.textContent = def.name;
        const s = o.doc.createElement('small'); s.textContent = `${this.size(def.id).join(' × ')} · ${def.mode === 'fullscreen' ? 'Fullscreen' : 'Window'}`;
        el.append(t, s);
        el.style.display = 'flex';
        clearTimeout(o.identTimer);
        o.identTimer = setTimeout(() => { el.style.display = 'none'; }, 3000);
      });
    }

    // Everything about an output that isn't a cue: background, pin, pattern, video black.
    applyLook(id) { this.applyRes(id); this.applyBg(id); this.applyPin(id); this.applyPattern(id); this.applyBlack(id, 0); }
    applyBg(id) {
      const o = this.get(id), def = this.def(id); if (!o || !def) return;
      const bg = def.bg || {};
      o.bg.style.backgroundColor = bg.mode === 'color' ? (bg.color || '#000000') : '#000';
      o.bg.style.backgroundImage = bg.mode === 'image' && bg.file ? `url("${Model.fileUrl(bg.file)}")` : 'none';
      o.bg.style.backgroundSize = bg.fit === 'cover' ? 'cover' : bg.fit === 'fill' ? '100% 100%' : 'contain';
    }

    // ---------- video black ----------
    setBlack(on, fade = 0.5) {
      this.black = !!on;
      for (const id of this.wins.keys()) this.applyBlack(id, fade);
      this.host.renderBlack();
    }
    applyBlack(id, fade) {
      const o = this.get(id); if (!o) return;
      o.blackEl.style.transition = `opacity ${Math.max(0, fade)}s linear`;
      o.blackEl.style.opacity = this.black ? '1' : '0';
    }

    // ---------- test patterns ----------
    setPattern(id, kind) {
      if (kind) this.patterns[id] = kind; else delete this.patterns[id];
      if (kind) this.ensure(id);
      this.applyPattern(id);
      this.host.renderBlack();
    }
    setPatternAll(kind) { this.host.show.settings.outputs.forEach(o => this.setPattern(o.id, kind)); }
    applyPattern(id) {
      const o = this.get(id), def = this.def(id); if (!o) return;
      const kind = this.patterns[def.id];
      let cv = o.doc.getElementById('pattern');
      if (!kind) { if (cv) cv.remove(); return; } // off = no canvas at all
      if (!cv) { cv = o.doc.createElement('canvas'); cv.id = 'pattern'; o.stage.append(cv); }
      drawPattern(cv, kind, def, o.win);
    }
    anyPattern() { return Object.keys(this.patterns).length > 0; }

    // ---------- render resolution ----------
    // 'auto' (default, nothing changes): the picture is as big as the window/display. A fixed size
    // (1280x720, 1920x1080, 3840x2160) lays every cue out on a canvas of that size, which is then
    // scaled to fit the window with black bars.
    size(id) {
      const o = this.get(id), def = this.def(id);
      const m = o && def && /^(\d+)x(\d+)$/.exec(def.res || '');
      return m ? [+m[1], +m[2]] : [o ? o.win.innerWidth : 0, o ? o.win.innerHeight : 0];
    }
    applyRes(id) {
      const o = this.get(id), def = this.def(id); if (!o || !def) return;
      const m = /^(\d+)x(\d+)$/.exec(def.res || '');
      const s = o.scaler.style;
      if (!m) { s.cssText = ''; return; } // auto: back to inset:0, no transform
      const W = +m[1], H = +m[2], k = Math.min(o.win.innerWidth / W, o.win.innerHeight / H);
      s.inset = 'auto';
      s.left = Math.round((o.win.innerWidth - W * k) / 2) + 'px';
      s.top = Math.round((o.win.innerHeight - H * k) / 2) + 'px';
      s.width = W + 'px'; s.height = H + 'px';
      s.transform = `scale(${k})`;
    }

    // ---------- corner pin ----------
    applyPin(id) {
      const o = this.get(id), def = this.def(id); if (!o) return;
      const pin = def.pin;
      const on = pin && pin.on && !isDefaultPin(pin.pts);
      const [pw, ph] = this.size(id);
      const m = on ? pinMatrix(pw, ph, pin.pts) : null;
      o.stage.style.transform = m || ''; // off: no transform, no extra compositing
      if (this.pinEditing === def.id) this.drawPinUi(def.id);
    }
    editPin(id, on) {
      const def = this.def(id); if (!def) return;
      if (this.pinEditing && this.pinEditing !== def.id) this.editPin(this.pinEditing, false);
      const o = on ? this.ensure(def.id) : this.get(def.id);
      if (on) {
        def.pin = def.pin || { on: true, pts: DEFAULT_PIN.map(p => [...p]) };
        def.pin.on = true;
        this.pinEditing = def.id;
        if (!this.patterns[def.id]) { this.pinPattern = true; this.setPattern(def.id, 'grid'); }
        this.drawPinUi(def.id);
        this.applyPin(def.id);
      } else {
        if (this.pinEditing === def.id) this.pinEditing = null;
        if (this.pinPattern) { this.pinPattern = false; this.setPattern(def.id, ''); }
        if (o) { o.pinui.style.display = 'none'; o.pinui.innerHTML = ''; o.doc.body.style.cursor = ''; }
      }
      this.host.renderBlack();
    }
    resetPin(id) {
      const def = this.def(id); if (!def) return;
      def.pin = { on: def.pin ? def.pin.on : false, pts: DEFAULT_PIN.map(p => [...p]) };
      this.applyPin(def.id);
      this.host.markDirty();
    }
    drawPinUi(id) {
      const o = this.get(id), def = this.def(id); if (!o || !def.pin) return;
      const ui = o.pinui, d = o.doc, W = o.win.innerWidth, H = o.win.innerHeight;
      ui.style.display = 'block'; d.body.style.cursor = 'default';
      ui.innerHTML = '';
      const pts = def.pin.pts, D = () => this.def(id); // handlers look the def up again: the host may replace the show settings (split replica)
      const svg = d.createElementNS('http://www.w3.org/2000/svg', 'svg');
      const poly = d.createElementNS('http://www.w3.org/2000/svg', 'polygon');
      poly.setAttribute('points', pts.map(([x, y]) => `${x * W},${y * H}`).join(' '));
      poly.setAttribute('fill', 'none'); poly.setAttribute('stroke', '#ffd400'); poly.setAttribute('stroke-width', '2');
      svg.append(poly); ui.append(svg);
      const tip = d.createElement('div'); tip.className = 'tip';
      tip.innerHTML = `CORNER PIN · ${def.name}<br><small>Drag the 4 corners · arrow keys nudge the last corner (Shift = ×10) · double-click a corner to reset it · Done in Settings › Video Outputs</small>`;
      ui.append(tip);
      pts.forEach((p, i) => {
        const hd = d.createElement('div'); hd.className = 'h';
        hd.style.left = `${p[0] * W}px`; hd.style.top = `${p[1] * H}px`;
        hd.title = ['Top-left', 'Top-right', 'Bottom-right', 'Bottom-left'][i];
        hd.addEventListener('pointerdown', (e) => {
          e.preventDefault(); hd.setPointerCapture(e.pointerId); this.pinLast = i;
          const move = (ev) => {
            const nx = Math.max(-0.5, Math.min(1.5, ev.clientX / o.win.innerWidth)), ny = Math.max(-0.5, Math.min(1.5, ev.clientY / o.win.innerHeight));
            D().pin.pts[i] = [Math.round(nx * 10000) / 10000, Math.round(ny * 10000) / 10000];
            hd.style.left = `${ev.clientX}px`; hd.style.top = `${ev.clientY}px`;
            poly.setAttribute('points', D().pin.pts.map(([x, y]) => `${x * W},${y * H}`).join(' '));
            const m = pinMatrix(W, H, D().pin.pts); if (m) o.stage.style.transform = m;
          };
          const up = () => { hd.removeEventListener('pointermove', move); this.host.markDirty(); this.host.pinChanged && this.host.pinChanged(); };
          hd.addEventListener('pointermove', move);
          hd.addEventListener('pointerup', up, { once: true });
        });
        hd.addEventListener('dblclick', () => { D().pin.pts[i] = [...DEFAULT_PIN[i]]; this.applyPin(def.id); this.host.markDirty(); });
        ui.append(hd);
      });
      if (!o.pinKeys) {
        o.pinKeys = true;
        o.win.addEventListener('keydown', (e) => {
          if (this.pinEditing !== def.id || this.pinLast == null || !e.key.startsWith('Arrow')) return;
          e.preventDefault(); e.stopImmediatePropagation();
          const step = (e.shiftKey ? 10 : 1) / Math.max(o.win.innerWidth, o.win.innerHeight);
          const p = D().pin.pts[this.pinLast];
          if (e.key === 'ArrowLeft') p[0] -= step; if (e.key === 'ArrowRight') p[0] += step;
          if (e.key === 'ArrowUp') p[1] -= step; if (e.key === 'ArrowDown') p[1] += step;
          this.applyPin(def.id); this.host.markDirty();
        }, true);
      }
    }
  }
  OutputManager.RESOLUTIONS = { auto: 'Auto (display size)', '1280x720': '720p (1280×720)', '1920x1080': '1080p (1920×1080)', '3840x2160': '4K (3840×2160)' };
  OutputManager.PATTERNS = PATTERNS;
  OutputManager.pinMatrix = pinMatrix;

  // One AudioContext per (window, output device). Contexts belong to the window that owns the media element.
  // sampleRate: the show's engine rate, so every cue is mixed at the same rate whatever its file's rate.
  function getAudioContext(win, deviceId, sampleRate) {
    win.__spCtx = win.__spCtx || {};
    const key = `${deviceId || 'default'}|${sampleRate || 'auto'}`;
    let ctx = win.__spCtx[key];
    if (ctx && ctx.state !== 'closed') return ctx;
    const Ctor = win.AudioContext;
    try { ctx = new Ctor(sampleRate ? { latencyHint: 'interactive', sampleRate } : { latencyHint: 'interactive' }); }
    catch (e) { console.warn('Sample rate not supported, using device rate', e); ctx = new Ctor({ latencyHint: 'interactive' }); }
    ctx.__spDnReady = ctx.audioWorklet.addModule(new URL('denoise-worklet.js', location.href).href).catch(e => console.warn('denoise worklet', e));
    ctx.__spDsReady = ctx.audioWorklet.addModule(new URL('deess-worklet.js', location.href).href).catch(e => console.warn('de-esser worklet', e));
    ctx.__spScReady = ctx.audioWorklet.addModule(new URL('sccomp-worklet.js', location.href).href).catch(e => console.warn('sidechain worklet', e));
    if (deviceId && ctx.setSinkId) ctx.setSinkId(deviceId).catch(e => { console.error('Audio device unavailable, using default', e); ctx.__spLost = true; if (window.onAudioSinkFail) window.onAudioSinkFail(); });
    // Preload the VST insert worklet so VST cues attach quickly on GO.
    if (window.VstHost) ctx.__spVstReady = ctx.audioWorklet.addModule(VstHost.WORKLET_URL).catch(e => console.warn('VST worklet', e));
    win.__spCtx[key] = ctx;
    return ctx;
  }

  window.OutputManager = OutputManager;
  window.getAudioContext = getAudioContext;

  // Compare the devices the cached contexts were routed to with what is plugged in. Returns labels of
  // missing ones; re-routes contexts whose device has come back.
  const sinkLabels = {};
  const noteSinkLabels = (devs) => devs.forEach(d => { if (d.label) sinkLabels[d.deviceId] = d.label; });
  window.noteSinkLabels = noteSinkLabels;
  async function checkAudioDevices(wins) {
    const devs = (await navigator.mediaDevices.enumerateDevices()).filter(d => d.kind === 'audiooutput');
    noteSinkLabels(devs);
    const have = new Set(devs.map(d => d.deviceId)), lost = new Set();
    for (const w of wins) for (const [k, ctx] of Object.entries(w.__spCtx || {})) {
      const id = k.split('|')[0];
      if (id === 'default' || ctx.state === 'closed') continue;
      if (!have.has(id)) { ctx.__spLost = true; lost.add(sinkLabels[id] || id); }
      else if (ctx.__spLost) { // device is back (or setSinkId failed while it is present): report, then retry routing
        lost.add(sinkLabels[id] || id);
        ctx.setSinkId(id).then(() => { ctx.__spLost = false; if (window.onAudioSinkFail) window.onAudioSinkFail(); }, e => console.error('Audio device re-route failed', e));
      }
    }
    return [...lost];
  }
  window.checkAudioDevices = checkAudioDevices;
})();
