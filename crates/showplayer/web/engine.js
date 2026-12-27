// Playback engine: runs cues, handles pre/post waits, continue modes, loops, fades, groups.
(function () {
  const M = Model;
  const DENOISE_URL = new URL('denoise-worklet.js', location.href).href;
  const DEESS_URL = new URL('deess-worklet.js', location.href).href;
  const SC_URL = new URL('sccomp-worklet.js', location.href).href;
  const INSTANT = new Set(['start', 'stop', 'pause', 'devamp', 'goto', 'memo', 'arm', 'disarm', 'load', 'reset', 'retarget', 'midi', 'network', 'script']);
  // Effective play count: LOOP ALL (cart toggle) makes every audio/video cue loop forever.
  // LOOP ALL is per cart: it applies to cues placed on a cart whose LOOP ALL is on.
  // HOST interface (everything the engine needs from its embedder; no window.app access). In the app the host
  // is the App instance (transport.js is wired behind linkNext/cueFinished/playhead); tests pass a fake.
  //   data:   show {cues, settings:{sampleRate, defaultDevice, seamlessLoops, escMode, panicTime}}, playhead (id|null),
  //           missing (Set of cue ids), loopAllCues (Set of cue ids), outputs {get(id), ensure(id)},
  //           media? {warnPlayback(cue), info: Map}, vst? {active(cue), attach(run, gains, win), detach(run)}
  //   calls:  onRunsChanged(), setPlayhead(id, select), markPlayed(cue), toast(msg, kind),
  //           linkNext(run, handover?, wrap?) -> Run|null (sync), cueFinished(run)
  const loopsOf = (host, c) => (host && host.loopAllCues && host.loopAllCues.has(c.id) && (c.type === 'video' || c.type === 'audio')) ? 0 : c.loops;
  const now = () => performance.now() / 1000;
  const clamp01 = (v) => Math.max(0, Math.min(1, v));
  const GEO = new Set(['posX', 'posY', 'scaleX', 'scaleY', 'rotation']);
  const shapes = {
    linear: (p) => p,
    scurve: (p) => p * p * (3 - 2 * p),
    fast: (p) => 1 - Math.pow(1 - p, 2),
    slow: (p) => p * p,
  };

  class Clock {
    constructor() { this.acc = 0; this.since = now(); this.paused = false; }
    get t() { return this.acc + (this.paused ? 0 : now() - this.since); }
    pause() { if (!this.paused) { this.acc = this.t; this.paused = true; } }
    resume() { if (this.paused) { this.since = now(); this.paused = false; } }
  }

  class Run {
    constructor(cue, opts, host) {
      this.host = host;
      this.cue = cue;
      this.id = cue.id;
      this.state = 'prewait';
      this.clock = new Clock();
      this.parentRun = opts.parentRun || null;
      this.noContinue = !!opts.noContinue;
      this.completed = false;
      this.anims = [];
      this.gainMul = 1;
      this.visMul = 1;
      this.levelDb = cue.volume ?? 0;
      this.opacity = cue.opacity ?? 1;
      this.posX = cue.posX || 0; this.posY = cue.posY || 0; this.scaleX = cue.scaleX ?? 1; this.scaleY = cue.scaleY ?? 1; this.rotation = cue.rotation || 0; // geometry a Fade cue can move
      this.loopsDone = 0;
      this.devamped = false;
      this.startAt = opts.startAt; // file time to begin at (waveform preview from cursor)
      this.preview = !!opts.preview; // auditioning from the editor (shown as "preview" on carts)
      this.jog = !!opts.jog;         // loaded by the scrub bar (paused, no fade-in / pre-wait)
      this.xfadeFrom = opts.xfadeFrom || null; // crossfade: the cue this one takes over from
      this.xfadeTime = opts.xfadeTime || 0;
      this.extraWait = opts.extraWait > 0 ? opts.extraWait : 0; // fade to black (stopped by hand): wait for black before starting
      if (this.jog) this.clock.acc = this.pw;
      // Fired late by an auto-continue tick: start the clock that far in, so chained cues stay on
      // their ideal timeline instead of accumulating each tick's lateness.
      if (opts.lateBy > 0 && opts.lateBy < 1) this.clock.acc = opts.lateBy;
      this.startedAt = now();
    }
    get pw() { return (this.cue.preWait || 0) + (this.extraWait || 0); }
    get actionTime() { return Math.max(0, this.clock.t - this.pw); }
    animate(prop, to, dur, curve = 'scurve', onDone) {
      this.anims = this.anims.filter(a => a.prop !== prop);
      if (dur <= 0) { this[prop] = to; onDone && onDone(); return; }
      this.anims.push({ prop, from: this[prop], to, t0: this.clock.t, dur, curve, onDone });
    }
    hasAnim(prop) { return this.anims.some(a => a.prop === prop); }

    // Timing info for displays (seconds of the action phase).
    timing() {
      const c = this.cue;
      if (this.state === 'prewait') return { phase: 'prewait', elapsed: this.clock.t, total: this.pw, remaining: this.pw - this.clock.t };
      if (c.type === 'video' || c.type === 'audio') {
        const el = this.el;
        if (el && el.plan) { const pt = el.planTiming(); return { phase: this.state, elapsed: pt.elapsed, total: pt.total, remaining: pt.infinite ? (1 - pt.loopPos) * pt.segLen / (c.rate || 1) : pt.total - pt.elapsed, loopPos: pt.loopPos, loop: 1, infinite: pt.infinite, segLen: pt.segLen, rate: c.rate || 1 }; }
        const dur = el && isFinite(el.duration) ? el.duration : c.duration;
        const segStart = c.start || 0;
        const segEnd = c.end > 0 && c.end < dur ? c.end : dur;
        const segLen = Math.max(0.001, segEnd - segStart);
        const rate = c.rate || 1;
        const pos = el ? Math.max(0, Math.min(segLen, el.currentTime - segStart)) : 0;
        const elapsed = (this.loopsDone * segLen + pos) / rate;
        const infinite = loopsOf(this.host, c) === 0 && !this.devamped;
        const loopsTotal = infinite ? Infinity : Math.max(this.loopsDone + 1, loopsOf(this.host, c) || 1);
        const total = loopsTotal * segLen / rate;
        const remaining = infinite ? (segLen - pos) / rate : total - elapsed;
        return { phase: this.state, elapsed, total, remaining, loopPos: pos / segLen, loop: this.loopsDone + 1, infinite, segLen, rate };
      }
      if (c.type === 'timer') {
        const tl = M.timerLeft(c, this.actionTime - (this.timerT0 || 0), this.timerAdj || 0);
        if (tl.up) return { phase: this.state, elapsed: tl.v, total: Infinity, remaining: Infinity };
        const total = tl.total != null ? tl.total : (this.timerSpan || (this.timerSpan = Math.max(0.001, tl.left)));
        return { phase: this.state, elapsed: Math.max(0, total - tl.left), total, remaining: tl.left };
      }
      const total = ['wait', 'fade', 'image', 'text', 'midifile', 'timecode'].includes(c.type) && c.duration > 0 ? c.duration : Infinity;
      const elapsed = this.actionTime;
      return { phase: this.state, elapsed, total, remaining: total - elapsed };
    }
  }

  class Engine {
    constructor(h) {
      this.host = h;
      this.runs = new Map();
      this.continues = []; // pending auto-continues: { clock, due, cue, parentRun }
      this.panicUntil = 0;
      this.rev = 0;
      setInterval(() => this.tick(), 5);
    }

    find(id) { return M.find(this.host.show.cues, id); }
    nextSibling(cue) {
      const sib = M.siblings(this.host.show.cues, cue.id);
      const i = sib.findIndex(c => c.id === cue.id);
      return i >= 0 ? sib[i + 1] || null : null;
    }
    activeRuns() { return [...this.runs.values()]; }

    // ---------- snapshot (docs/process-split.md step 2) ----------
    // Plain data (structuredClone-safe: no elements, nodes or functions). The UI renders only from this.
    // Time fields are valid at `at` (performance seconds); views interpolate with Engine.view / Engine.fileAt.
    state() {
      const at = now(), h = this.host, o = h.outputs || {};
      return { rev: ++this.rev, at, playhead: h.playhead || null,
        runs: [...this.runs.values()].map(r => this.snap(r, at)),
        outputs: { black: !!o.black, open: o.wins && o.isOpen ? [...o.wins.keys()].filter(k => o.isOpen(k)) : [], patterns: { ...(o.patterns || {}) }, pin: o.pinEditing || null },
        lostSinks: [...(h.lostSinks || [])] };
    }
    snap(r, at) {
      const c = r.cue, g = r.g, el = r.el, media = c.type === 'video' || c.type === 'audio';
      const adv = r.state === 'prewait' ? !r.clock.paused : media ? !!(el && !el.paused) : !r.clock.paused; // does tm move with real time?
      const sc = g && g.sc && c.compSidechain;
      return { id: r.id, cueId: c.id, type: c.type, number: c.number, name: c.name, timeDisplay: c.timeDisplay, loops: c.loops,
        timerWarnOn: c.timerWarnOn, timerWarnAt: c.timerWarnAt, timerCritOn: c.timerCritOn, timerCritAt: c.timerCritAt, state: r.state, startedAt: r.startedAt, at, adv,
        t: r.clock.t, tm: r.timing(), mt: media && el && el.currentTime != null ? el.currentTime : null, rate: (el && el.playbackRate) || c.rate || 1,
        preview: r.preview, devamped: r.devamped, handingOver: !!r.handingOver, parentId: r.parentRun ? r.parentRun.id : null,
        cartId: r.cartId ?? null, sqIdx: r.sqIdx ?? null, listNext: r.listNext, editLoop: !!r.editLoop, stopping: r.state === 'stopping',
        levelDb: r.levelDb, hasG: !!g, peak: r.state === 'paused' ? null : this.meter(r),
        gr: g ? (sc ? (g.scGR || 0) : -g.comp.reduction) : 0, ds: g ? (g.dsGR || 0) : 0 };
    }
    // timing() of a snapshot run, advanced to time t (performance seconds) so bars / clocks stay smooth between snapshots.
    static view(rs, t) {
      const d = rs.adv ? Math.max(0, t - rs.at) : 0, m = rs.tm;
      if (!d) return m;
      return { ...m, elapsed: m.elapsed + d, remaining: m.remaining - d, ...(m.segLen ? { loopPos: Math.min(1, m.loopPos + d * m.rate / m.segLen) } : {}) };
    }
    // Media file time of a snapshot run at time t (null when it has no media position).
    static fileAt(rs, t) { return rs && rs.mt != null ? rs.mt + (rs.adv ? Math.max(0, t - rs.at) * rs.rate : 0) : null; }

    // ---------- firing ----------
    fire(cue, opts = {}) {
      if (!cue) return null;
      const existing = this.runs.get(cue.id);
      if (existing) {
        if (existing.state === 'paused' && !opts.restart) { this.resume(cue); return existing; }
        this.destroyRun(existing);
      }
      this.continues = this.continues.filter(c => c.cue.id !== cue.id);
      // Transition handed over by the cue before it (its Crossfade / Fade to black to next).
      const tr = !opts.preview && !opts.jog ? opts.handover : null;
      if (tr && tr.kind === 'xfade' && tr.from && tr.from !== existing) opts = { ...opts, xfadeFrom: tr.from, xfadeTime: tr.d };
      else if (tr && tr.kind === 'ftb') opts = { ...opts, extraWait: tr.d };
      const run = new Run(cue, opts, this.host);
      this.runs.set(cue.id, run);
      if (cue.continueMode === 'auto-continue' && !run.noContinue) {
        this.continues.push({ clock: run.clock, due: run.pw + (cue.postWait || 0), cue, parentRun: run.parentRun });
      }
      if (!(run.pw > 0) || run.jog) this.startAction(run);
      if (opts.startPaused && this.runs.get(cue.id) === run) this.pauseRun(run);
      this.host.onRunsChanged();
      return run;
    }

    continueNext(cue, parentRun, lateBy = 0, handover = null) {
      const next = this.nextSibling(cue);
      if (!next) return null;
      if (parentRun && !this.runs.has(parentRun.id)) return null; // group was stopped
      if (handover && this.isLive(next)) return null; // already playing (started by hand): don't restart it
      const r = this.fire(next, { parentRun, lateBy, handover });
      if (this.host.playhead === next.id) {
        const after = this.nextSibling(next);
        this.host.setPlayhead(after ? after.id : null);
      }
      return r;
    }
    isLive(cue) { const r = this.runs.get(cue.id); return !!r && r.state !== 'stopping'; }

    startAction(run) {
      const c = run.cue;
      run.state = 'running';
      if (!c.armed) { this.complete(run); this.releaseXfade(run); return; }
      if (!run.preview && !run.jog) this.host.markPlayed(c);
      try {
        switch (c.type) {
          case 'video': case 'audio': this.startMedia(run); break;
          case 'image': case 'text': case 'timer': this.startVisual(run); break;
          case 'wait': break;
          case 'midifile': this.startMidiFile(run); break;
          case 'timecode': this.startTimecode(run); break;
          case 'fade': this.startFade(run); break;
          case 'group': this.startGroup(run); break;
          case 'start': { const t = this.find(c.target); this.complete(run); if (t) this.fire(t, { restart: false }); break; }
          case 'stop': {
            const t = c.target ? this.find(c.target) : null;
            this.complete(run);
            if (t) this.stop(t, c.fadeTime); else this.stopAll(c.fadeTime, run);
            break;
          }
          case 'pause': {
            const t = c.target ? this.find(c.target) : null;
            this.complete(run);
            if (t) this.togglePause(t); else this.togglePauseAll();
            break;
          }
          case 'devamp': { const t = this.runs.get(c.target); if (t) this.devamp(t); this.complete(run); break; }
          case 'goto': { this.complete(run); if (c.target) this.host.setPlayhead(c.target); break; }
          case 'arm': case 'disarm': {
            const t = this.find(c.target), on = c.type === 'arm';
            this.complete(run);
            if (t) { const ids = [t, ...M.descendants(t)].map(x => { x.armed = on; return x.id; }); if (this.host.armChanged) this.host.armChanged(ids, on); }
            break;
          }
          case 'load': { // hold the target paused, ready to resume from the load time (negative: counted back from its end)
            const t = this.find(c.target), live = t && this.runs.get(t.id);
            this.complete(run);
            if (t && !live) { const len = t.end || t.duration || 0, at = c.loadTime < 0 ? Math.max(0, len + c.loadTime) : (c.loadTime || 0); this.fire(t, { startPaused: true, startAt: at }); }
            break;
          }
          case 'midi': { // unpatched = does nothing; a bad message tells the operator and sends nothing
            this.complete(run);
            if (c.midiPort && window.MidiOut && this.host.midiSend) {
              const r = window.MidiOut.encodeCue(c);
              if (r.error) this.host.toast(`MIDI cue ${c.number || ''} "${c.name}": ${r.error}`, 'error'); else this.host.midiSend(c.midiPort, r.bytes, c);
            }
            break;
          }
          case 'network': { // sent by the playback side; a failure is shown, never silent
            this.complete(run);
            if (this.host.netSend) this.host.netSend({ protocol: c.netProtocol, host: c.netHost, port: c.netPort, kind: c.netKind, address: c.netAddress, args: c.netArgs, text: c.netText, eol: c.netEol, hex: c.netHex }, c);
            break;
          }
          case 'script': { // runs in an isolated worker on the playback side; never blocks the show
            this.complete(run);
            if (this.host.scriptRun) this.host.scriptRun(c);
            break;
          }
          case 'light': { // sets levels on the playback side's lighting state; a bad cue is shown, never silent. With a fade it runs for the fade time (so Auto-follow waits for it)
            if (this.host.lightSet) this.host.lightSet(c);
            if (!(c.lightFade > 0)) this.complete(run);
            break;
          }
          case 'retarget': { // the cue it points at gets a new target (checked: both must exist)
            const t = this.find(c.target), nt = this.find(c.newTarget);
            this.complete(run);
            if (t && nt && t.id !== nt.id && M.TYPES[t.type].target) { t.target = nt.id; if (this.host.targetChanged) this.host.targetChanged(t.id, nt.id); }
            break;
          }
          case 'reset': { // stop the target (and the cues inside it) and clear their played mark
            const t = this.find(c.target);
            this.complete(run);
            if (t) { this.stop(t, 0); if (this.host.unplayed) this.host.unplayed([t, ...M.descendants(t)].map(x => x.id)); }
            break;
          }
          default: this.complete(run);
        }
      } catch (e) {
        console.error(e);
        this.host.toast(`Cue ${c.number || ''} "${c.name}" failed: ${e.message}`, 'error');
        this.complete(run);
      }
      this.releaseXfade(run);
      this.host.onRunsChanged();
    }

    // Called when a cue's action has finished. keep=true leaves it on screen (hold last frame).
    complete(run, keep = false) {
      if (run.completed) return;
      run.completed = true;
      if (!keep) this.destroyRun(run);
      if (run.followedEarly) { /* the next cue already started (transition) */ }
      // Fade to black reached black (or a crossfade cue too short to overlap): now the next cue starts.
      else if (run.ftbStarted || (run.cue.xfadeNext && run.cue.xfadeTime > 0)) this.advance(run, null);
      else if (run.cue.continueMode === 'auto-follow' && !run.noContinue) this.continueNext(run.cue, run.parentRun);
      // Link to next: the next cue (list / group) or next square (cart) starts; the last wraps to the first.
      else if (run.cue.linkNext && !run.noContinue && !run.preview && !run.jog && !INSTANT.has(run.cue.type)) this.host.linkNext(run);
      // A group set to "sequence" plays its children in their order, one after the other.
      else if (run.parentRun && run.parentRun.cue.mode === 'sequence' && run.cue.continueMode === 'none' && !run.noContinue) this.continueNext(run.cue, run.parentRun);
      else if (run.parentRun && run.parentRun.cue.mode === 'playlist' && run.cue.continueMode === 'none' && !run.noContinue) this.playlistNext(run);
      // Played to the end: the next cue becomes the standby (control cues finish instantly — skip them).
      if (!INSTANT.has(run.cue.type) && !run.parentRun && !run.preview && !run.jog && !run.linked && !run.finishedNotified) { run.finishedNotified = true; this.host.cueFinished(run); }
      this.host.onRunsChanged();
    }

    // ---------- media ----------
    // ---------- preload (standby video ready on its output, paused on its first frame) ----------
    // Only for outputs that are already open; at most a couple of elements, created once per standby.
    syncPreloads(cues) {
      this.preloads = this.preloads || new Map();
      const want = new Set();
      for (const c of cues) {
        if (!c || c.type !== 'video' || !c.file || this.runs.has(c.id) || this.host.missing.has(c.id)) continue;
        const o = this.host.outputs.get(c.output);
        if (!o) continue;
        want.add(c.id);
        const p = this.preloads.get(c.id);
        if (p && p.file === c.file && p.outputId === o.id && !p.win.closed) {
          if (Math.abs((p.start || 0) - (c.start || 0)) > 0.001 && p.el.readyState >= 1) { p.el.currentTime = c.start || 0; p.start = c.start || 0; }
          continue;
        }
        if (p) this.dropPreload(c.id);
        if (want.size > 3) continue;
        const layer = o.doc.createElement('div');
        layer.className = 'layer'; layer.style.opacity = '0'; layer.style.zIndex = '0';
        const el = o.doc.createElement('video');
        el.preload = 'auto'; el.playsInline = true; el.muted = true;
        el.src = M.fileUrl(c.file);
        el.addEventListener('loadedmetadata', () => { if (c.start > 0) el.currentTime = c.start; }, { once: true });
        layer.appendChild(el);
        o.stage.appendChild(layer);
        this.preloads.set(c.id, { el, layer, file: c.file, start: c.start || 0, outputId: o.id, win: o.win });
      }
      for (const id of [...this.preloads.keys()]) if (!want.has(id)) this.dropPreload(id);
    }
    dropPreload(id) {
      const p = this.preloads && this.preloads.get(id);
      if (!p) return;
      this.preloads.delete(id);
      try { p.el.pause(); p.el.removeAttribute('src'); p.el.load(); p.layer.remove(); } catch {}
    }
    takePreload(c, outputId) {
      const p = this.preloads && this.preloads.get(c.id);
      if (!p) return null;
      this.preloads.delete(c.id);
      if (p.file !== c.file || p.outputId !== outputId || p.win.closed || p.el.error) { try { p.el.removeAttribute('src'); p.el.load(); p.layer.remove(); } catch {} return null; }
      p.el.muted = false;
      p.layer.style.opacity = ''; p.layer.style.zIndex = '';
      p.layer.parentNode.appendChild(p.layer); // on top of what's already playing, like a new layer
      return p;
    }

    // ---------- transitions to the next cue ----------
    // Set on the outgoing cue: Crossfade (it fades out while the next fades in) or Fade to black (it fades
    // out, then the next fades in from black). Returns what the incoming cue should do, or null.
    // Used when a cart / the list (MULTIPLAY off) stops this cue because another one is starting by hand.
    handOver(pr) {
      if (!pr || pr.state === 'stopping' || pr.handingOver || !(pr.g || pr.layer)) return null;
      const c = pr.cue;
      if (c.xfadeNext && c.xfadeTime > 0) { pr.handingOver = true; pr.followedEarly = true; return { kind: 'xfade', d: c.xfadeTime, from: pr }; }
      if (c.ftbNext && c.ftbTime > 0 && pr.layer) { pr.followedEarly = true; this.stopRun(pr, c.ftbTime); return { kind: 'ftb', d: c.ftbTime }; }
      return null;
    }
    // Where this cue goes next: auto-follow / group sequence → the cue below; started from a cart → the next
    // square; from the list → the cue below (Link to next wraps the last one round to the first).
    advance(run, handover) {
      const c = run.cue;
      if (run.noContinue || run.preview || run.jog || c.continueMode === 'auto-continue') return null;
      const seqParent = run.parentRun && run.parentRun.cue.mode === 'sequence' && c.continueMode === 'none';
      let nr = null;
      if (c.continueMode === 'auto-follow' || seqParent || (!c.linkNext && run.cartId == null && run.listNext === undefined)) nr = this.continueNext(c, run.parentRun, 0, handover);
      else nr = this.host.linkNext(run, handover, !!c.linkNext);
      run.linked = true; // the next cue is playing (or there is none): this one finishing doesn't move the standby
      return nr;
    }
    // Transitions at the end of a cue (set on the outgoing cue):
    //  Crossfade — the next cue starts 'time' before the end and the two crossfade on the same layer.
    //  Fade to black — the last 'time' ramps smoothly down to black; at black, the next cue starts.
    followEarly(run, remaining) {
      const c = run.cue;
      if (run.followedEarly || run.noContinue || run.preview || run.jog || run.state !== 'running' || c.continueMode === 'auto-continue') return;
      if (c.xfadeNext && c.xfadeTime > 0) {
        if (!(remaining <= c.xfadeTime)) return;
        run.followedEarly = true; run.handingOver = true;
        const d = Math.max(0.05, remaining);
        const nr = this.advance(run, { kind: 'xfade', d, from: run });
        // Nothing to take over (no next cue, or it's already playing): fade out on its own.
        if (!nr && this.runs.get(run.id) === run && run.state === 'running') this.stopRun(run, d);
      } else if (c.ftbNext && c.ftbTime > 0 && run.layer && !run.ftbStarted) {
        if (!(remaining <= c.ftbTime)) return;
        run.ftbStarted = true; run.autoFaded = true; // (overrides the cue's own Fade out)
        const d = Math.max(0, remaining);
        run.animate('visMul', 0, d, 'linear');
        run.animate('gainMul', 0, d, 'scurve');
      }
    }
    // The incoming side of a crossfade. The two meet on the same layer with no dip: whichever is on top
    // fades (the new cue fades in over the old one, or — if the new one sits on a lower layer — the old one
    // fades away to reveal it). Sound: the old fades out while the new fades in. Returns the new cue's fade-in.
    xfadeIn(run) {
      const A = run.xfadeFrom, d = run.xfadeTime;
      run.xfadeFrom = null;
      if (!A || A === run || this.runs.get(A.id) !== A || !(d > 0)) return run.cue.fadeIn;
      A.handingOver = true; A.followedEarly = true; A.linked = true;
      A.state = 'stopping'; A.completed = true;
      this.continues = this.continues.filter(x => x.parentRun !== A && x.cue.id !== A.id);
      let fi = d;
      if (A.layer) {
        const sameScreen = run.layer && run.outputId === A.outputId;
        const below = sameScreen && Math.round(run.cue.layer || 1) < Math.round(A.cue.layer || 1);
        if (!sameScreen) A.animate('visMul', 0, d, 'linear');
        else if (below) { A.animate('visMul', 0, d, 'linear'); fi = 0; }
        // else: the old picture stays at full under the new one until it's covered, then goes.
      }
      A.animate('gainMul', 0, d, 'scurve', () => this.destroyRun(A));
      return fi;
    }
    // A crossfade handed to a cue that doesn't take over a picture / sound (control cue, not armed…):
    // the old cue just fades out.
    releaseXfade(run) {
      const A = run.xfadeFrom;
      if (!A) return;
      run.xfadeFrom = null;
      if (this.runs.get(A.id) === A && A.state !== 'stopping') this.stopRun(A, run.xfadeTime || 0.05);
    }

    // Starting a cue with "Replace layer": fade out other cues on the same output + layer.
    replaceOnLayer(run) {
      const c = run.cue;
      if (!c.replaceLayer || !run.outputId) return;
      const fade = Math.max(0.05, c.fadeIn || 0);
      for (const r of this.activeRuns()) {
        if (r === run || r.outputId !== run.outputId || !r.layer || r.state === 'stopping') continue;
        if (Math.round(r.cue.layer || 1) !== Math.round(c.layer || 1)) continue;
        this.stopRun(r, fade);
      }
    }

    startMedia(run) {
      const c = run.cue;
      if (!c.file) throw new Error('no media file');
      if (!run.preview && !run.jog && this.host.media) this.host.media.warnPlayback(c);
      const isVideo = c.type === 'video';
      let win = window, layer = null, pre = null;
      if (isVideo) {
        const o = this.host.outputs.ensure(c.output);
        if (!o) throw new Error('output window could not be opened');
        win = o.win; run.outputId = o.id;
        pre = this.takePreload(c, o.id);
        if (pre) { layer = pre.layer; run.preloaded = true; }
        else {
          layer = o.doc.createElement('div');
          layer.className = 'layer';
          o.stage.appendChild(layer);
        }
      }
      // Looping audio cues play from a decoded buffer for gapless, sample-accurate loops.
      const rate = this.host.show.settings.sampleRate;
      // (A decoded buffer can't keep the pitch at another speed: those cues use the media element.)
      const pitchLock = (c.rate || 1) !== 1 && c.holdPitch !== false;
      const hasSlices = !isVideo && Array.isArray(c.slices) && c.slices.length > 0; // slices play from the decoded buffer too
      const buf = !isVideo && (loopsOf(this.host, c) !== 1 || hasSlices) && !pitchLock && window.LoopBuffers ? LoopBuffers.get(c.file, rate) : null;
      if (hasSlices && !buf) this.host.toast(pitchLock ? `"${c.name}": slices need the normal pitch setting; playing the whole file` : `"${c.name}": still decoding for slices; playing the whole file this time`, 'warn');
      let el;
      if (buf) {
        const ctx = getAudioContext(win, c.device || this.host.show.settings.defaultDevice, rate);
        el = new BufferPlayer(ctx, buf, c);
        run.bufferMode = true;
      } else if (pre) {
        el = pre.el;
      } else {
        el = win.document.createElement(isVideo ? 'video' : 'audio');
        el.preload = 'auto';
        el.playsInline = true;
        el.src = M.fileUrl(c.file);
        if (layer) layer.appendChild(el);
      }
      run.el = el; run.layer = layer; run.win = win;
      const fullFile = !(c.start > 0) && !(c.end > 0);
      // Looping video: two players take turns (the next pass is cued up and starts on the exact
      // frame the current one ends), so loops have no freeze or black gap.
      run.dual = isVideo && loopsOf(this.host, c) !== 1 && this.host.show.settings.seamlessLoops !== false;
      if (run.bufferMode && !el.plan) el.loop = loopsOf(this.host, c) !== 1;
      else if (!run.dual && loopsOf(this.host, c) === 0 && fullFile) el.loop = true;
      if (run.dual) {
        const el2 = win.document.createElement('video');
        el2.preload = 'auto'; el2.playsInline = true;
        el2.style.visibility = 'hidden'; el2.style.zIndex = '1'; el.style.zIndex = '2';
        el2.src = M.fileUrl(c.file);
        el2.addEventListener('loadedmetadata', () => { el2.currentTime = c.start || 0; }, { once: true });
        el2.addEventListener('ended', () => { if (run.el === el2) run.ended = true; });
        el2.addEventListener('error', () => { if (run.el2 === el2) { console.warn('Loop player B failed; falling back to single player'); run.dual = false; } });
        layer.insertBefore(el2, el);
        run.el2 = el2; run.loopLead = 0.03;
      }
      el.addEventListener('ended', () => { if (run.el === el) run.ended = true; });
      const onMediaError = (ev) => {
        const el = ev.currentTarget; // el or el2: whichever is on screen now (run.el swaps on seamless loops)
        if (!this.runs.has(run.id) || run.el !== el) return;
        // A bad frame (decode error) shouldn't kill the cue mid-show: reload and resume just past it.
        if (el.error && el.error.code === 3 && (run.recoveries || 0) < 3) {
          run.recoveries = (run.recoveries || 0) + 1;
          const t = Math.max(run.lastTime || 0, el.currentTime || 0, run.startAt ?? c.start ?? 0) + 0.1 * run.recoveries;
          console.warn(`Recovering "${c.name}" from decode error at ${t.toFixed(2)}s`);
          el.addEventListener('loadedmetadata', () => {
            el.currentTime = t; el.playbackRate = c.rate || 1;
            if (run.state === 'running') el.play().catch(() => {});
          }, { once: true });
          el.src = M.fileUrl(c.file);
          return;
        }
        const err = el.error ? ['', 'aborted', 'network error', 'decode error', 'format not supported'][el.error.code] : 'unknown';
        this.host.toast(`Cannot play "${c.name}": ${err}`, 'error');
        this.complete(run);
      };
      el.addEventListener('error', onMediaError);
      if (run.el2) run.el2.addEventListener('error', onMediaError);
      this.buildAudio(run, win);
      const fi = run.xfadeFrom ? this.xfadeIn(run) : c.fadeIn;
      if (fi > 0 && !run.jog) { run.gainMul = 0; run.visMul = 0; run.animate('gainMul', 1, fi, 'scurve'); run.animate('visMul', 1, fi, 'linear'); }
      this.applyAll(run);
      this.replaceOnLayer(run);
      const begin = () => {
        if (!this.runs.has(run.id)) return;
        const t = run.startAt != null ? run.startAt : (c.start || 0);
        if (Math.abs(el.currentTime - t) > 0.001 && (!el.plan || run.startAt != null)) el.currentTime = t; // a preloaded player is already there; slices start at the first slice
        el.playbackRate = c.rate || 1;
        if (run.state !== 'paused') el.play().catch(e => console.warn(e));
      };
      if (el.readyState >= 1) begin(); else el.addEventListener('loadedmetadata', begin, { once: true });
    }

    // Seamless video loop: start player B a moment before A reaches the loop end; as soon as B's
    // first frame is on screen, hide A and swap roles (A rewinds and waits for the next pass).
    // B is started `loopLead` before A's end (its measured start-up time), sitting under A on its first
    // frame; the moment A's last frame is done, A is hidden — so B's first frame follows A's last one.
    tickDual(run, segStart, segEnd) {
      const A = run.el, B = run.el2, c = run.cue;
      const loopsWanted = !run.devamped && (loopsOf(this.host, c) === 0 || run.loopsDone + 1 < loopsOf(this.host, c));
      if (!run.fd) run.fd = 1 / (((this.host.media && this.host.media.info.get(c.file)) || {}).video || { fps: 30 }).fps;
      if (run.swapping) return true; // the output window's refresh loop is handling it
      if (!loopsWanted || !B || B.readyState < 2) return false;
      const rate = c.rate || 1;
      if ((segEnd - A.currentTime) / rate > 0.3) return false;
      // Last 0.3 s of the pass: decide on the output window's own screen refreshes (rAF), so the
      // switch lands on the right refresh instead of whenever the 5 ms engine timer happens to run.
      run.swapping = true;
      if (Math.abs(B.currentTime - segStart) > 0.001) B.currentTime = segStart;
      B.playbackRate = rate;
      const win = run.win, wnow = () => win.performance.now();
      let done = false, played = false, lastTs = 0, vsync = 1 / 60, tEnd = 0;
      // 1) On the refresh before A's clock runs out: hide A, show B (paused on its first frame).
      // 2) About when A would have ended: start B, so its first frame is on screen for a full frame.
      const swap = () => {
        A.style.visibility = 'hidden'; A.style.zIndex = '1';
        B.style.visibility = 'visible'; B.style.zIndex = '2';
        // A keeps playing (hidden) to its end so its sound isn't cut mid-wave; parked in finishSwap.
        run.el = B; run.el2 = A; run.ended = false;
        run.loopsDone++;
        run.lastTime = B.currentTime;
      };
      const playB = () => {
        played = true;
        const t0 = wnow();
        B.play().then(() => {
          // Start-up time (until B shows its 2nd frame, minus one frame), smoothed → next pass's lead.
          if (B.requestVideoFrameCallback) B.requestVideoFrameCallback(() => {
            const lat = (wnow() - t0) / 1000 - run.fd / rate;
            run.loopLead = Math.max(0.003, Math.min(0.1, 0.7 * run.loopLead + 0.3 * Math.max(0, lat)));
          });
        }).catch(() => {});
      };
      run.finishSwap = () => { // safety net / immediate completion
        if (done) return; done = true;
        clearTimeout(run.swapTimer);
        if (!this.runs.has(run.id) || !run.swapping) return;
        if (run.el === A) swap();
        if (!played) playB();
        run.swapping = false;
        // Park A at the in-point once its last few milliseconds have played (sound overlaps, no click).
        const park = () => {
          if (run.el2 !== A) return;
          if (!this.runs.has(run.id) || A.paused || A.ended || A.currentTime >= segEnd - 0.003) { A.pause(); A.currentTime = segStart; return; }
          win.requestAnimationFrame(park);
        };
        park();
      };
      const step = (ts) => {
        if (done || !this.runs.has(run.id) || !run.swapping) return;
        if (lastTs) vsync = 0.8 * vsync + 0.2 * Math.min(0.05, Math.max(0.004, (ts - lastTs) / 1000));
        lastTs = ts;
        if (run.el === A) {
          const rem = (segEnd - A.currentTime) / rate;
          if (A.ended || rem <= vsync * 1.5) { tEnd = wnow() + Math.max(0, rem) * 1000; swap(); }
        }
        if (run.el === B && wnow() >= tEnd - (run.loopLead + vsync * 0.8) * 1000) { run.finishSwap(); return; }
        win.requestAnimationFrame(step);
      };
      win.requestAnimationFrame(step);
      run.swapTimer = setTimeout(() => run.finishSwap && run.finishSwap(), 900); // safety net (window not refreshing)
      return true;
    }
    cancelSwap(run) {
      if (!run.dual || !run.swapping) return;
      clearTimeout(run.swapTimer);
      run.swapping = false; // stops the refresh loop
      // el2 is always the standby player (B before the switch, A after it).
      const standby = run.el2;
      if (standby) { standby.pause(); standby.style.visibility = 'hidden'; }
    }

    tickMedia(run) {
      const el = run.el, c = run.cue;
      if (!el || el.readyState < 1 || run.state !== 'running') return;
      const dur = el.duration;
      const segStart = c.start || 0;
      const segEnd = c.end > 0 && c.end < dur ? c.end : dur;
      if (el.plan) { if (run.devamped) el.loop = false; }
      else if (el.loop) {
        if (el.currentTime + 0.25 < (run.lastTime || 0)) run.loopsDone++;
        if (run.devamped) el.loop = false;
        // Finite loop count on a buffer cue: let the last pass run out instead of wrapping.
        if (loopsOf(this.host, c) > 1 && run.loopsDone + 1 >= loopsOf(this.host, c)) el.loop = false;
      }
      run.lastTime = el.currentTime;
      if (run.dual && this.tickDual(run, segStart, segEnd)) return;
      const atEnd = run.ended || (segEnd < dur - 0.02 && el.currentTime >= segEnd);
      if (atEnd) {
        run.ended = false;
        const infinite = loopsOf(this.host, c) === 0 && !run.devamped;
        if (!el.plan && !run.devamped && (infinite || run.loopsDone + 1 < loopsOf(this.host, c))) {
          run.loopsDone++;
          el.currentTime = segStart;
          el.play().catch(() => {});
        } else if (c.type === 'video' && c.endAction === 'hold') {
          el.pause();
          if (segEnd < dur) el.currentTime = segEnd;
          run.state = 'holding';
          this.complete(run, true);
        } else {
          this.complete(run);
        }
        return;
      }
      if ((c.xfadeNext || c.ftbNext) && !run.followedEarly && c.endAction !== 'hold') { const tt = run.timing(); if (!tt.infinite) this.followEarly(run, tt.remaining); }
      if (c.fadeOut > 0 && !run.autoFaded && c.endAction !== 'hold' && !c.xfadeNext && !c.ftbNext) {
        const t = run.timing();
        if (!t.infinite && t.remaining <= c.fadeOut) {
          run.autoFaded = true;
          run.animate('gainMul', 0, t.remaining, 'scurve');
          run.animate('visMul', 0, t.remaining, 'linear');
        }
      }
    }

    buildAudio(run, win) {
      const c = run.cue;
      const ctx = getAudioContext(win, c.device || this.host.show.settings.defaultDevice, this.host.show.settings.sampleRate);
      if (ctx.state === 'suspended') ctx.resume();
      const g = { ctx };
      g.src = run.bufferMode ? run.el.output : ctx.createMediaElementSource(run.el);
      g.trim = ctx.createGain();
      if (run.el2) { g.src2 = ctx.createMediaElementSource(run.el2); g.src2.connect(g.trim); }
      g.trim.channelCount = 2; g.trim.channelCountMode = 'explicit'; g.trim.channelInterpretation = 'speakers';
      g.split = ctx.createChannelSplitter(2);
      g.gL = ctx.createGain(); g.gR = ctx.createGain();
      g.merge = ctx.createChannelMerger(2);
      g.hpf = ctx.createBiquadFilter(); g.hpf.type = 'highpass';
      g.lpf = ctx.createBiquadFilter(); g.lpf.type = 'lowpass';
      g.low = ctx.createBiquadFilter(); g.low.type = 'lowshelf'; g.low.frequency.value = 200;
      g.mid = ctx.createBiquadFilter(); g.mid.type = 'peaking'; g.mid.Q.value = 0.9;
      g.high = ctx.createBiquadFilter(); g.high.type = 'highshelf'; g.high.frequency.value = 6000;
      // SSL-style shelves: the classic console shelf has a small opposite 'bump' just past the corner
      // (boost the lows → slight dip above; the 'Pultec-ish' musical curve). Two gentle bells add it.
      g.lowBump = ctx.createBiquadFilter(); g.lowBump.type = 'peaking';
      g.highBump = ctx.createBiquadFilter(); g.highBump.type = 'peaking';
      g.comp = ctx.createDynamicsCompressor();
      g.makeup = ctx.createGain();
      g.pan = ctx.createStereoPanner();
      g.fader = ctx.createGain();
      // Extra effect slot (after pan, before the fader): echo or notch, off by default and transparent when off.
      g.fxIn = ctx.createGain(); g.fxOut = ctx.createGain();
      g.fxNotch = ctx.createBiquadFilter(); g.fxNotch.type = 'peaking'; g.fxNotch.gain.value = 0;
      g.fxDelay = ctx.createDelay(1.5); g.fxFb = ctx.createGain(); g.fxWet = ctx.createGain();
      g.fxFb.gain.value = 0; g.fxWet.gain.value = 0;
      g.analyser = ctx.createAnalyser(); g.analyser.fftSize = 1024;
      g.src.connect(g.trim); g.trim.connect(g.split);
      g.split.connect(g.gL, 0); g.split.connect(g.gR, 1);
      g.merge.connect(g.hpf); g.hpf.connect(g.lpf); g.lpf.connect(g.low); g.low.connect(g.lowBump); g.lowBump.connect(g.mid); g.mid.connect(g.highBump); g.highBump.connect(g.high);
      g.high.connect(g.comp); g.comp.connect(g.makeup); g.pan.connect(g.fxIn);
      g.fxIn.connect(g.fxNotch); g.fxNotch.connect(g.fxOut); g.fxNotch.connect(g.fxDelay);
      g.fxDelay.connect(g.fxFb); g.fxFb.connect(g.fxDelay); g.fxDelay.connect(g.fxWet); g.fxWet.connect(g.fxOut);
      g.fxOut.connect(g.fader);
      // Cues with VST inserts stay silent until the insert is attached, so no unprocessed audio leaks out.
      if (!(this.host.vst && this.host.vst.active(c))) g.makeup.connect(g.pan);
      g.fader.connect(ctx.destination); g.fader.connect(g.analyser);
      run.g = g;
      this.route(run);
      // VST3 inserts (if any) are spliced in between make-up gain and pan once the host is ready.
      if (this.host.vst) this.host.vst.attach(run, g, win);
    }

    route(run) {
      const g = run.g; if (!g) return;
      const mode = run.cue.channelMode || 'stereo';
      if (g.mode === mode) return;
      g.mode = mode;
      g.gL.disconnect(); g.gR.disconnect();
      if (g.mx) g.mx.forEach(n => n.disconnect());
      if (mode === 'matrix') { // four crosspoints: L→L, L→R, R→L, R→R (levels set in applyAudio)
        if (!g.mx) g.mx = [0, 1, 2, 3].map(() => g.ctx.createGain());
        g.gL.connect(g.mx[0]); g.gL.connect(g.mx[1]); g.gR.connect(g.mx[2]); g.gR.connect(g.mx[3]);
        g.mx[0].connect(g.merge, 0, 0); g.mx[1].connect(g.merge, 0, 1); g.mx[2].connect(g.merge, 0, 0); g.mx[3].connect(g.merge, 0, 1);
        return;
      }
      const L = [], R = [];
      if (mode === 'stereo') { L.push(0); R.push(1); }
      else if (mode === 'swap') { L.push(1); R.push(0); }
      else if (mode === 'mono') { L.push(0, 1); R.push(0, 1); }
      else if (mode === 'left') { L.push(0, 1); }
      else if (mode === 'right') { R.push(0, 1); }
      L.forEach(ch => g.gL.connect(g.merge, 0, ch));
      R.forEach(ch => g.gR.connect(g.merge, 0, ch));
    }

    // Splice the denoiser worklet in (merge -> denoise -> hpf) the first time it's turned up.
    ensureDenoise(run) {
      const g = run.g;
      if (!g || g.dn || g.dnPending) return;
      g.dnPending = true;
      const ctx = g.ctx, win = run.win;
      if (!ctx.__spDnReady) ctx.__spDnReady = ctx.audioWorklet.addModule(DENOISE_URL);
      ctx.__spDnReady.then(() => {
        if (run.g !== g) return;
        const node = new win.AudioWorkletNode(ctx, 'sp-denoise', { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2], channelCount: 2, channelCountMode: 'explicit' });
        g.merge.disconnect();
        g.merge.connect(node);
        node.connect(g.hpf);
        g.dn = node;
        this.applyAudio(run);
      }).catch(e => { console.error('denoiser', e); this.host.toast('Denoiser unavailable: ' + e.message, 'error'); });
    }

    // Splice the de-esser worklet in (EQ high shelf -> de-esser -> compressor) the first time it's on.
    ensureDeess(run) {
      const g = run.g;
      if (!g || g.ds || g.dsPending) return;
      g.dsPending = true;
      const ctx = g.ctx, win = run.win;
      if (!ctx.__spDsReady) ctx.__spDsReady = ctx.audioWorklet.addModule(DEESS_URL);
      ctx.__spDsReady.then(() => {
        if (run.g !== g) return;
        const node = new win.AudioWorkletNode(ctx, 'sp-deess', { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2], channelCount: 2, channelCountMode: 'explicit' });
        node.port.onmessage = (e) => { g.dsGR = e.data; };
        g.high.disconnect();
        g.high.connect(node);
        node.connect(g.comp);
        g.ds = node;
        this.applyAudio(run);
      }).catch(e => { console.error('de-esser', e); this.host.toast('De-esser unavailable: ' + e.message, 'error'); });
    }

    // Splice the sidechain compressor in (comp → sidechain → make-up) the first time a key cue is chosen.
    ensureSidechain(run) {
      const g = run.g;
      if (!g || g.sc || g.scPending) return;
      g.scPending = true;
      const ctx = g.ctx, win = run.win;
      if (!ctx.__spScReady) ctx.__spScReady = ctx.audioWorklet.addModule(SC_URL);
      ctx.__spScReady.then(() => {
        if (run.g !== g) return;
        const node = new win.AudioWorkletNode(ctx, 'sp-sccomp', { numberOfInputs: 2, numberOfOutputs: 1, outputChannelCount: [2], channelCount: 2, channelCountMode: 'explicit' });
        node.port.onmessage = (e) => { g.scGR = e.data; };
        g.comp.disconnect();
        g.comp.connect(node, 0, 0);
        node.connect(g.makeup);
        g.sc = node;
        this.applyAudio(run);
      }).catch(e => { console.error('sidechain', e); this.host.toast('Sidechain unavailable: ' + e.message, 'error'); });
    }
    // Keep the key connected: the chosen cue's audio (post-fader) feeds input 2 while both are playing.
    // Same audio context → direct; another window / device → through a MediaStream.
    linkKey(run) {
      const g = run.g; if (!g || !g.sc) return;
      const id = run.cue.compOn ? run.cue.compSidechain : '';
      const key = id ? this.runs.get(id) : null;
      const kg = key && key.g && key !== run ? key.g : null;
      if (g.keyFrom === kg) return;
      if (g.keySrc) { try { g.keySrc.disconnect(); } catch {} g.keySrc = null; }
      g.keyFrom = kg;
      if (!kg) return;
      try {
        if (kg.ctx === g.ctx) { kg.fader.connect(g.sc, 0, 1); g.keySrc = { disconnect: () => kg.fader.disconnect(g.sc) }; }
        else {
          if (!kg.keyOut) { kg.keyOut = kg.ctx.createMediaStreamDestination(); kg.fader.connect(kg.keyOut); }
          const src = g.ctx.createMediaStreamSource(kg.keyOut.stream);
          src.connect(g.sc, 0, 1); g.keySrc = src;
        }
      } catch (e) { console.warn('sidechain key', e); }
    }

    // Fader only (used by gain automation on every tick).
    // Mute silences a cue. Solo: while any playing audio cue is soloed, every cue that is not soloed is silent.
    silenced(run) { return !!run.cue.mute || (this.soloOn === true && !run.cue.solo); }
    updateSolo() {
      const on = this.activeRuns().some(r => r.cue.solo && r.g && r.state !== 'stopping');
      if (on === this.soloOn) return;
      this.soloOn = on;
      for (const r of this.activeRuns()) if (r.g) this.applyFader(r);
    }
    applyFader(run) {
      const g = run.g; if (!g) return;
      const v = this.silenced(run) ? 0 : M.dbToGain(run.levelDb) * run.gainMul;
      run.lastFader = v;
      g.fader.gain.setTargetAtTime(v, g.ctx.currentTime, 0.012);
    }
    // Fades only move the level and the opacity: touch just those (at the 5 ms tick), and only when they change —
    // not the whole effect chain and transform, which would queue dozens of automation events per cue per tick.
    applyLevels(run) {
      if (run.g) {
        const v = this.silenced(run) ? 0 : M.dbToGain(run.levelDb) * run.gainMul;
        const l = run.lastFader;
        if (l == null || Math.abs(v - l) > Math.max(1e-6, l * 0.002) || (v === 0 && l !== 0)) this.applyFader(run);
      }
      if (run.layer) {
        const op = String(clamp01(run.opacity * run.visMul));
        if (run.layer.style.opacity !== op) run.layer.style.opacity = op;
      }
    }

    applyAudio(run) {
      const g = run.g; if (!g) return;
      // 'Bypass all effects': every built-in effect reads as off; the cue's settings themselves are untouched.
      const c = run.cue.afxBypass ? Object.assign(Object.create(run.cue), { hpfOn: false, lpfOn: false, eqOn: false, compOn: false, denoiseOn: false, deessOn: false, deessListen: false, fxType: 'off' }) : run.cue;
      const t = g.ctx.currentTime, set = (param, v) => param.setTargetAtTime(v, t, 0.012);
      const nyq = g.ctx.sampleRate / 2 - 100;
      this.route(run);
      if (c.deessOn) this.ensureDeess(run);
      if (g.ds) {
        const P = (n) => g.ds.parameters.get(n);
        set(P('enabled'), c.deessOn ? 1 : 0); set(P('threshold'), c.deessThresh);
        set(P('freq'), c.deessFreq); set(P('q'), c.deessQ); set(P('hp'), 20); set(P('lp'), 20000); // detection = band at Freq / Q only
        set(P('listen'), c.deessOn && c.deessListen ? 1 : 0);
      }
      const dn = c.denoiseOn ? (c.denoise || 0) : 0;
      if (dn > 0) this.ensureDenoise(run);
      if (g.dn) set(g.dn.parameters.get('amount'), Math.max(0, Math.min(1, dn / 100)));
      set(g.trim.gain, Math.pow(10, (c.trimDb || 0) / 20));
      if (g.mx) M.matrixGains(c.matrix).forEach((v, i) => set(g.mx[i].gain, v));
      const k = c.channelMode === 'mono' ? 0.5 : 1;
      set(g.gL.gain, (c.invertL ? -1 : 1) * k);
      set(g.gR.gain, (c.invertR ? -1 : 1) * k);
      set(g.hpf.frequency, c.hpfOn ? c.hpf : 10);
      set(g.lpf.frequency, Math.min(nyq, c.lpfOn ? c.lpf : nyq));
      // EQ voiced after an SSL channel strip (same knobs):
      //  · shelves with the console's 'bump' — an opposite ~18 % bell an octave past the corner
      //  · mid bell with proportional Q: it narrows as you boost / cut harder (gentle small moves, focused big ones)
      const lo = c.eqOn ? c.eqLow : 0, mi = c.eqOn ? c.eqMid : 0, hi = c.eqOn ? c.eqHigh : 0;
      const lf = c.eqLowFreq || 200, hf = Math.min(nyq, c.eqHighFreq || 6000);
      set(g.low.gain, lo); set(g.low.frequency, lf);
      set(g.lowBump.frequency, Math.min(nyq, lf * 2.2)); set(g.lowBump.Q, 1.1); set(g.lowBump.gain, -0.18 * lo);
      set(g.mid.gain, mi);
      set(g.mid.frequency, c.eqMidFreq || 1000);
      set(g.mid.Q, (c.eqMidQ || 0.9) * (0.65 + 0.06 * Math.abs(mi)));
      set(g.high.gain, hi); set(g.high.frequency, hf);
      set(g.highBump.frequency, Math.max(20, hf / 2.2)); set(g.highBump.Q, 1.1); set(g.highBump.gain, -0.18 * hi);
      // Sidechain: the worklet compressor (keyed by another cue) replaces the built-in one.
      const scOn = !!(c.compOn && c.compSidechain);
      if (scOn) this.ensureSidechain(run);
      if (g.sc) {
        const P = (n) => g.sc.parameters.get(n);
        set(P('threshold'), c.compThreshold); set(P('ratio'), scOn ? Math.max(1, c.compRatio) : 1);
        set(P('attack'), c.compAttack); set(P('release'), c.compRelease);
      }
      if (c.compOn && scOn) {
        set(g.comp.threshold, 0); set(g.comp.ratio, 1); g.comp.knee.value = 0;
        set(g.makeup.gain, Math.pow(10, (c.compMakeup || 0) / 20));
      } else if (c.compOn) {
        set(g.comp.threshold, c.compThreshold); set(g.comp.ratio, Math.max(1, c.compRatio));
        g.comp.attack.value = c.compAttack; g.comp.release.value = c.compRelease; g.comp.knee.value = 6;
        set(g.makeup.gain, Math.pow(10, (c.compMakeup || 0) / 20));
      } else {
        set(g.comp.threshold, 0); set(g.comp.ratio, 1); g.comp.knee.value = 0; set(g.makeup.gain, 1);
      }
      set(g.pan.pan, c.pan || 0);
      this.applyExtraFx(g, c, nyq, set);
      set(g.fader.gain, this.silenced(run) ? 0 : M.dbToGain(run.levelDb) * run.gainMul);
    }

    // Extra effect slot: 'echo' (delay with feedback and mix) or 'notch' (narrow cut); anything else is transparent.
    applyExtraFx(g, c, nyq, set) {
      const type = c.fxType || 'off';
      const echo = type === 'echo', notch = type === 'notch';
      const fb = Math.max(0, Math.min(90, +c.fxFeedback || 0)) / 100;
      set(g.fxDelay.delayTime, Math.max(0.02, Math.min(1.5, +c.fxTime || 0.35)));
      set(g.fxFb.gain, echo ? fb : 0);
      set(g.fxWet.gain, echo ? Math.max(0, Math.min(100, +c.fxMix || 0)) / 100 : 0);
      g.fxNotch.type = notch ? 'notch' : 'peaking';
      set(g.fxNotch.frequency, Math.min(nyq, Math.max(20, +c.fxFreq || 1000)));
      set(g.fxNotch.Q, Math.max(0.3, +c.fxQ || 8));
      set(g.fxNotch.gain, 0);
    }

    meter(run) {
      const g = run && run.g; if (!g) return null;
      const buf = new Float32Array(g.analyser.fftSize);
      g.analyser.getFloatTimeDomainData(buf);
      let peak = 0; for (const v of buf) { const a = Math.abs(v); if (a > peak) peak = a; }
      return peak;
    }

    // ---------- image / text ----------
    startVisual(run) {
      const c = run.cue;
      const o = this.host.outputs.ensure(c.output);
      if (!o) throw new Error('output window could not be opened');
      run.outputId = o.id; run.win = o.win;
      const layer = o.doc.createElement('div');
      layer.className = 'layer';
      if (c.type === 'image') {
        if (!c.file) throw new Error('no image file');
        const img = o.doc.createElement('img');
        img.src = M.fileUrl(c.file);
        img.onerror = () => this.host.toast(`Cannot load image "${c.name}"`, 'error');
        layer.appendChild(img); run.el = img;
      } else {
        const t = o.doc.createElement('div');
        t.className = 'txt';
        layer.appendChild(t); run.el = t;
        if (c.type === 'timer') {
          // Progress bar along the top / bottom edge of the output (shown when the cue's Bar setting asks for it).
          const bar = o.doc.createElement('div');
          bar.style.cssText = 'position:absolute;left:0;width:100%;transform-origin:0 50%;display:none';
          layer.appendChild(bar); run.bar = bar;
        }
      }
      o.stage.appendChild(layer);
      run.layer = layer;
      const fi = run.xfadeFrom ? this.xfadeIn(run) : c.fadeIn;
      if (fi > 0) { run.visMul = 0; run.animate('visMul', 1, fi, 'linear'); }
      this.applyAll(run);
      this.replaceOnLayer(run);
    }

    tickVisual(run) {
      const c = run.cue;
      if (c.type === 'text' && c.textMode && c.textMode !== 'static') this.updateText(run);
      if (c.type === 'timer') {
        const tl = this.updateTimer(run);
        if (run.state !== 'running' || c.timerEnd !== 'stop' || !tl || tl.up || tl.bad) return;
        // "Stop at 0": the fade-out (if any) ends exactly at zero, then the cue completes (auto-follow / link fire).
        if (c.fadeOut > 0 && !run.autoFaded && tl.left <= c.fadeOut) { run.autoFaded = true; run.animate('visMul', 0, Math.max(0, tl.left), 'linear'); }
        if (tl.left <= 0) this.complete(run);
        return;
      }
      if (run.state !== 'running' || !(c.duration > 0)) return;
      const t = run.actionTime;
      if (c.xfadeNext || c.ftbNext) this.followEarly(run, c.duration - t);
      if (c.fadeOut > 0 && !run.autoFaded && !c.xfadeNext && !c.ftbNext && t >= c.duration - c.fadeOut) {
        run.autoFaded = true;
        run.animate('visMul', 0, Math.max(0, c.duration - t), 'linear');
      }
      if (t >= c.duration) this.complete(run);
    }

    applyDisplay(run) {
      const c = run.cue, layer = run.layer;
      if (!layer) return;
      layer.style.zIndex = String(Math.round(c.layer || 1));
      layer.style.opacity = String(clamp01(run.opacity * run.visMul));
      const sy = c.lockScale ? run.scaleX : run.scaleY;
      const cs = M.cropStyle(c);
      // Anchor: the point the picture turns and scales around, in % from its centre (0 = centre, 100 = the right / top edge).
      const origin = `${50 + (c.anchorX || 0) / 2}% ${50 - (c.anchorY || 0) / 2}%`;
      if (layer.style.transformOrigin !== origin) layer.style.transformOrigin = origin;
      // Rotation X tips the picture over its horizontal axis, Y turns it over its vertical axis (a perspective makes the depth show);
      // Z is "Rotation". The pivot is the anchor point.
      const tilt = c.rotationX || c.rotationY ? `perspective(1200px) rotateX(${c.rotationX || 0}deg) rotateY(${c.rotationY || 0}deg) ` : '';
      layer.style.transform = `translate(${run.posX}%, ${-run.posY}%) ${tilt}rotate(${run.rotation}deg) scale(${run.scaleX * cs.flipX}, ${sy * cs.flipY})`;
      if (layer.style.clipPath !== cs.clipPath) layer.style.clipPath = cs.clipPath;
      if (layer.style.webkitMaskImage !== cs.mask) { layer.style.webkitMaskImage = cs.mask; layer.style.webkitMaskComposite = cs.mask ? 'source-in' : ''; layer.style.maskComposite = cs.mask ? 'intersect' : ''; }
      layer.style.filter = [
        c.brightness !== 100 && `brightness(${c.brightness}%)`, c.contrast !== 100 && `contrast(${c.contrast}%)`,
        c.saturate !== 100 && `saturate(${c.saturate}%)`, c.hue && `hue-rotate(${c.hue}deg)`, c.blur && `blur(${c.blur}px)`,
        c.grayscale && `grayscale(${c.grayscale}%)`, c.sepia && `sepia(${c.sepia}%)`, c.invert && `invert(${c.invert}%)`,
      ].filter(Boolean).join(' ') || 'none';
      const blend = c.blend && c.blend !== 'normal' ? c.blend : '';
      if (layer.style.mixBlendMode !== blend) layer.style.mixBlendMode = blend;
      const el = run.el;
      if (c.type === 'text' || c.type === 'timer') {
        const sig = [c.fontFamily, c.fontSize, c.bold, c.italic, c.textColor, c.align, c.valign, c.margin, c.bgColor, c.bgOpacity, c.letterSpacing, c.lineHeight,
          c.outlineOn, c.outlineWidth, c.outlineColor, c.shadowOn, c.shadowColor, c.shadowBlur, c.shadowX, c.shadowY,
          c.timerTabular, c.timerBar, c.timerBarHeight, c.timerBarColor, c.timerMode].join('|');
        if (run.textSig !== sig) { // style only changes when edited, not on every fade tick
          run.textSig = sig;
          if (c.type === 'timer') {
            // Fixed-width digits: the timer doesn't wobble sideways as the numbers change.
            el.style.fontVariantNumeric = c.timerTabular !== false ? 'tabular-nums' : '';
            run.tmColor = null; run.tmBar = null; // re-apply the live colour / bar after a style edit
            if (run.bar) {
              const on = (c.timerBar === 'top' || c.timerBar === 'bottom') && c.timerMode !== 'up';
              run.bar.style.display = on ? 'block' : 'none';
              run.bar.style.height = `${c.timerBarHeight || 1}vh`;
              run.bar.style.top = c.timerBar === 'top' ? '0' : ''; run.bar.style.bottom = c.timerBar === 'bottom' ? '0' : '';
            }
          }
          el.style.fontFamily = `'${c.fontFamily}', 'Segoe UI', sans-serif`;
          el.style.fontSize = `${c.fontSize}vh`;
          el.style.fontWeight = c.bold ? '700' : '400';
          el.style.fontStyle = c.italic ? 'italic' : 'normal';
          el.style.letterSpacing = `${c.letterSpacing || 0}em`;
          el.style.lineHeight = String(c.lineHeight || 1.15);
          el.style.color = c.textColor;
          el.style.textAlign = c.align;
          const hex = (c.bgColor || '#000000').replace('#', '');
          const [r, g, b] = [0, 2, 4].map(i => parseInt(hex.slice(i, i + 2), 16) || 0);
          el.style.background = `rgba(${r},${g},${b},${c.bgOpacity || 0})`;
          el.style.webkitTextStroke = c.outlineOn && c.outlineWidth > 0 ? `${c.outlineWidth}vh ${c.outlineColor}` : '';
          el.style.textShadow = c.shadowOn ? `${c.shadowX || 0}vh ${c.shadowY || 0}vh ${c.shadowBlur || 0}vh ${c.shadowColor}` : 'none';
          layer.style.justifyContent = c.align === 'left' ? 'flex-start' : c.align === 'right' ? 'flex-end' : 'center';
          layer.style.alignItems = c.valign === 'top' ? 'flex-start' : c.valign === 'bottom' ? 'flex-end' : 'center';
          layer.style.padding = `${c.margin || 0}vh`;
        }
        this.updateText(run);
      } else if (el) {
        const fit = { contain: 'contain', cover: 'cover', fill: 'fill', none: 'none' }[c.fit] || 'contain';
        if (el.style.objectFit !== fit) el.style.objectFit = fit;
        if (run.el2 && run.el2.style.objectFit !== fit) run.el2.style.objectFit = fit;
        // Scaling: smooth (default) or sharp, where enlarged pixels stay square.
        const sharp = c.scaling === 'sharp' ? 'pixelated' : '';
        if (el.style.imageRendering !== sharp) el.style.imageRendering = sharp;
        if (run.el2 && run.el2.style.imageRendering !== sharp) run.el2.style.imageRendering = sharp;
      }
    }

    // Live text (clock / countdown / count-up): only touches the DOM when the shown string changes.
    liveText(run) {
      const c = run.cue, mode = c.textMode || 'static';
      if (mode === 'static') return c.text;
      const two = (n) => String(n).padStart(2, '0');
      const dur = (s) => {
        s = Math.max(0, Math.ceil(s - 1e-6));
        const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = s % 60;
        return h ? `${h}:${two(m)}:${two(x)}` : `${two(m)}:${two(x)}`;
      };
      let t;
      if (mode === 'clock') {
        const d = new Date();
        t = c.clockFormat === 'HH:MM' ? `${two(d.getHours())}:${two(d.getMinutes())}`
          : c.clockFormat === 'h:MM AM' ? `${d.getHours() % 12 || 12}:${two(d.getMinutes())} ${d.getHours() < 12 ? 'AM' : 'PM'}`
          : `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
      } else if (mode === 'countdown') {
        let left;
        const to = /^(\d{1,2}):(\d{2})(?::(\d{2}))?$/.exec((c.countTo || '').trim());
        if (to) {
          const d = new Date(), target = new Date(d);
          target.setHours(+to[1], +to[2], +(to[3] || 0), 0);
          left = (target - d) / 1000;
        } else left = (c.countFrom || 0) - run.actionTime;
        t = dur(left);
      } else t = dur(run.actionTime + 0.999); // count-up shows whole seconds elapsed
      return /\{t\}/i.test(c.text || '') ? c.text.replace(/\{t\}/gi, t) : t;
    }
    // Timer cue: time text ({t} in the text), warning / critical colours, optional flash and progress bar.
    // DOM is only touched when something visible changes.
    updateTimer(run) {
      const c = run.cue, el = run.el;
      if (!el) return null;
      const tl = M.timerLeft(c, run.actionTime - (run.timerT0 || 0), run.timerAdj || 0);
      let t, state = '';
      if (tl.bad) t = '--:--';
      else if (tl.up) t = M.fmtTimer(tl.v, c, true);
      else if (tl.left > 0) {
        t = M.fmtTimer(tl.left, c);
        // the shown number is what decides the colour (no orange "1:01" that is really 1:00.4)
        const shown = c.timerTenths ? Math.ceil(tl.left * 10 - 1e-6) / 10 : Math.ceil(tl.left - 1e-6);
        state = c.timerCritOn && shown <= c.timerCritAt ? 'crit' : c.timerWarnOn && shown <= c.timerWarnAt ? 'warn' : '';
      } else {
        state = 'over';
        t = c.timerEnd === 'overtime' ? '+' + M.fmtTimer(-tl.left, c, true) : M.fmtTimer(0, c);
      }
      let s = c.timerEnd === 'message' && state === 'over' ? (c.timerEndText || '') : /\{t\}/i.test(c.text || '') ? c.text.replace(/\{t\}/gi, t) : t;
      if (s !== run.shownText) { run.shownText = s; el.textContent = s; }
      const col = state === 'over' || state === 'crit' ? (c.timerCritOn || state === 'over' ? c.timerCritColor : c.textColor) : state === 'warn' ? c.timerWarnColor : c.textColor;
      if (run.tmColor !== col) { run.tmColor = col; el.style.color = col; }
      // Flash (critical / at zero): a calm 1 Hz blink, never per-frame.
      const dim = c.timerFlash && (state === 'crit' || state === 'over') && Math.floor(performance.now() / 500) % 2 === 1;
      const op = dim ? '0.25' : '';
      if (el.style.opacity !== op) el.style.opacity = op;
      if (run.bar && (c.timerBar === 'top' || c.timerBar === 'bottom') && !tl.up) {
        const frac = tl.up || tl.bad ? 1 : Math.max(0, Math.min(1, tl.left / (tl.total != null ? Math.max(0.001, tl.total) : (run.timerSpan || (run.timerSpan = Math.max(0.001, tl.left))))));
        const bc = state && state !== '' ? col : c.timerBarColor;
        const key = frac.toFixed(4) + bc;
        if (run.tmBar !== key) { run.tmBar = key; run.bar.style.transform = `scaleX(${frac.toFixed(4)})`; run.bar.style.background = bc; }
      }
      return tl;
    }
    // Live +/- on a running timer (inspector buttons, OSC). Not running: changes its start value instead.
    adjustTimer(cue, secs) {
      const run = this.runs.get(cue.id);
      if (run && run.state !== 'stopping') {
        run.timerAdj = (run.timerAdj || 0) + secs;
        if (run.timerSpan) run.timerSpan = Math.max(0.001, run.timerSpan + secs);
        if (run.autoFaded && cue.timerEnd === 'stop') { const tl = M.timerLeft(cue, run.actionTime - (run.timerT0 || 0), run.timerAdj); if (tl.left > (cue.fadeOut || 0)) { run.autoFaded = false; run.animate('visMul', 1, 0.2, 'linear'); } }
        return true;
      }
      return false;
    }
    restartTimer(cue) {
      const run = this.runs.get(cue.id);
      if (!run || run.state === 'stopping') return false;
      run.timerT0 = run.actionTime; run.timerAdj = 0; run.timerSpan = 0; // counts again from the top (bar full again)
      if (run.autoFaded) { run.autoFaded = false; run.animate('visMul', 1, 0.2, 'linear'); }
      return true;
    }
    updateText(run) {
      if (run.cue.type === 'timer') { this.updateTimer(run); return; }
      if (!run.el || run.cue.type !== 'text') return;
      const s = this.liveText(run);
      if (s !== run.shownText) { run.shownText = s; run.el.textContent = s; }
    }

    applyAll(run) {
      if (run.el && (run.cue.type === 'video' || run.cue.type === 'audio') && run.el.playbackRate !== (run.cue.rate || 1)) {
        run.el.playbackRate = run.cue.rate || 1;
        if (run.el2) run.el2.playbackRate = run.cue.rate || 1;
      }
      if (run.el && 'preservesPitch' in run.el) {
        const keep = run.cue.holdPitch !== false;
        if (run.el.preservesPitch !== keep) run.el.preservesPitch = keep;
        if (run.el2 && run.el2.preservesPitch !== keep) run.el2.preservesPitch = keep;
      }
      this.applyDisplay(run);
      this.applyAudio(run);
    }

    // Gain automation: the level follows the purple line at the current file time (a running Fade cue wins).
    tickAutomation(run) {
      const c = run.cue;
      if (!run.g || !run.el || !c.gainAutoOn || !c.gainAuto || !c.gainAuto.length || run.hasAnim('levelDb')) return;
      const db = M.autoDb(c.gainAuto, run.el.currentTime);
      if (Math.abs(db - run.levelDb) > 0.01) { run.levelDb = db; this.applyFader(run); }
    }

    liveUpdate(cue) {
      const run = this.runs.get(cue.id);
      if (!run) return;
      if (!run.hasAnim('levelDb')) run.levelDb = cue.gainAutoOn && cue.gainAuto && cue.gainAuto.length && run.el ? M.autoDb(cue.gainAuto, run.el.currentTime) : (cue.volume ?? 0);
      if (!run.hasAnim('opacity')) run.opacity = cue.opacity ?? 1;
      for (const [k, d] of [['posX', 0], ['posY', 0], ['scaleX', 1], ['scaleY', 1], ['rotation', 0]]) if (!run.hasAnim(k)) run[k] = cue[k] ?? d;
      if (run.el && run.el.loop && !run.bufferMode && (loopsOf(this.host, cue) !== 0 || cue.start > 0 || cue.end > 0)) run.el.loop = false;
      // Looping audio plays from memory: give it the new in / out points too (trimming while it plays).
      if (run.bufferMode && run.el && run.el.setSegment) run.el.setSegment(cue.start, cue.end);
      this.applyAll(run);
    }

    seek(cue, fraction) {
      const run = this.runs.get(cue.id);
      if (!run || !run.el || !(run.cue.type === 'video' || run.cue.type === 'audio')) return;
      this.cancelSwap(run);
      const el = run.el, c = run.cue;
      const segStart = c.start || 0;
      const segEnd = c.end > 0 && c.end < el.duration ? c.end : el.duration;
      el.currentTime = segStart + (segEnd - segStart) * clamp01(fraction);
      run.lastTime = el.currentTime;
      if (run.state === 'holding') { run.state = 'running'; run.completed = false; el.play().catch(() => {}); }
    }

    // LOOP ALL toggled: re-apply loop behaviour to everything already playing.
    applyLoopAll() {
      for (const r of this.activeRuns()) {
        const c = r.cue;
        if (!r.el || !(c.type === 'video' || c.type === 'audio') || r.devamped) continue;
        const full = !(c.start > 0) && !(c.end > 0);
        if (r.bufferMode && r.el.plan) continue;
        if (r.bufferMode) r.el.loop = loopsOf(this.host, c) !== 1 && (loopsOf(this.host, c) === 0 || r.loopsDone + 1 < loopsOf(this.host, c));
        else if (!r.dual) r.el.loop = loopsOf(this.host, c) === 0 && full;
      }
    }

    // Seek to an absolute time in the media file (waveform click / scrub).
    seekTo(cue, fileTime) {
      const run = this.runs.get(cue.id);
      if (!run || !run.el || !(cue.type === 'video' || cue.type === 'audio')) return false;
      this.cancelSwap(run);
      const el = run.el;
      el.currentTime = Math.max(0, Math.min(isFinite(el.duration) ? el.duration - 0.01 : fileTime, fileTime));
      run.lastTime = el.currentTime;
      if (run.state === 'holding') { run.state = 'running'; run.completed = false; el.play().catch(() => {}); }
      return true;
    }
    fileTime(cue) {
      const run = this.runs.get(cue.id);
      return run && run.el && run.el.currentTime != null && (cue.type === 'video' || cue.type === 'audio') ? run.el.currentTime : null;
    }

    // ---------- fade ----------
    startFade(run) {
      const c = run.cue;
      const target = this.runs.get(c.target);
      if (!target) { this.complete(run); return; }
      const curve = c.curve === 'custom' ? M.curveFn(c.curvePts) : (c.curve || 'scurve');
      const rel = c.fadeRelative === true, dur = c.duration;
      // Relative: the "to" values are changes from where the target is now. Absolute: they are the destination.
      if (c.fadeVolume && target.g) target.animate('levelDb', rel ? target.levelDb + c.toVolume : c.toVolume, dur, curve === 'scurve' ? 'linear' : curve);
      if (c.fadeOpacity && target.layer) target.animate('opacity', clamp01(rel ? target.opacity + c.toOpacity : c.toOpacity), dur, curve);
      if (target.layer) {
        if (c.fadePos) { target.animate('posX', rel ? target.posX + c.toPosX : c.toPosX, dur, curve); target.animate('posY', rel ? target.posY + c.toPosY : c.toPosY, dur, curve); }
        if (c.fadeScale) {
          const sx = Math.max(0.01, rel ? target.scaleX * c.toScale : c.toScale); target.animate('scaleX', sx, dur, curve);
          if (!target.cue.lockScale) target.animate('scaleY', Math.max(0.01, rel ? target.scaleY * c.toScale : c.toScale), dur, curve);
        }
        if (c.fadeRot) target.animate('rotation', rel ? target.rotation + c.toRotation : c.toRotation, dur, curve);
      }
      run.fadeTarget = target;
    }
    tickFade(run) {
      if (run.state !== 'running') return;
      if (run.actionTime >= run.cue.duration) {
        const target = run.fadeTarget;
        this.complete(run);
        if (run.cue.stopWhenDone && target && this.runs.get(target.id) === target) this.stopRun(target, 0);
      }
    }

    // ---------- group ----------
    startGroup(run) {
      const kids = run.cue.children || [];
      if (!kids.length) { this.complete(run); return; }
      run.groupStarted = true;
      const mode = run.cue.mode;
      if (mode === 'sequence') this.fire(kids[0], { parentRun: run });
      else if (mode === 'playlist') { run.pl = { order: this.plOrder(run.cue, kids), i: 0, t0: run.clock.t }; this.fire(run.pl.order[0], { parentRun: run }); }
      else if (mode === 'first' || mode === 'firstonly') { // start the first child; "first" also moves the playhead to the second, so the next GO starts it
        this.fire(kids[0], { parentRun: run, noContinue: true });
        if (mode === 'first' && kids[1]) this.host.setPlayhead(kids[1].id);
      }
      else if (mode === 'random') this.fire(kids[Math.floor(this.rand() * kids.length)], { parentRun: run, noContinue: true });
      else kids.forEach(k => this.fire(k, { parentRun: run, noContinue: true }));
    }
    rand() { return Math.random(); }
    // Playlist order: the children as listed, or shuffled (Fisher-Yates) when the group says so.
    plOrder(cue, kids) {
      const o = [...kids];
      if (cue.playlistShuffle) for (let i = o.length - 1; i > 0; i--) { const j = Math.floor(this.rand() * (i + 1)); [o[i], o[j]] = [o[j], o[i]]; }
      return o;
    }
    // A playlist child finished: start the next in the order; at the end, go round again if the group loops (and the last pass took time, so a list of instant cues cannot spin).
    playlistNext(run) {
      const g = run.parentRun, pl = g && g.pl; if (!pl || !this.runs.has(g.id) || g.state === 'stopping') return;
      pl.i++;
      if (pl.i >= pl.order.length) {
        if (!g.cue.playlistLoop || g.clock.t - pl.t0 < 0.1) return;
        const kids = g.cue.children || []; pl.order = this.plOrder(g.cue, kids); pl.i = 0; pl.t0 = g.clock.t;
      }
      const next = pl.order[pl.i]; if (next && !this.isLive(next)) this.fire(next, { parentRun: g });
    }
    childRuns(run) { return this.activeRuns().filter(r => r.parentRun === run); }
    tickGroup(run) {
      if (!run.groupStarted) return;
      const kids = this.childRuns(run);
      const pending = this.continues.some(c => c.parentRun === run);
      if (!run.completed) {
        const busy = pending || kids.some(k => !k.completed);
        if (!busy) {
          if (kids.length) { run.state = 'holding'; this.complete(run, true); } else this.complete(run);
        }
      } else if (!kids.length && !pending) {
        this.destroyRun(run);
        this.host.onRunsChanged();
      }
    }

    // ---------- transport ----------
    stop(cue, fade = 0) {
      this.continues = this.continues.filter(c => c.cue.id !== cue.id);
      const run = this.runs.get(cue.id);
      if (run) this.stopRun(run, fade);
      this.host.onRunsChanged();
    }

    stopRun(run, fade = 0) {
      this.continues = this.continues.filter(c => c.parentRun !== run && c.cue.id !== run.id);
      const kids = this.childRuns(run);
      for (const k of kids) this.stopRun(k, fade);
      if (fade > 0 && run.cue.type === 'group' && kids.length) {
        // Let the children fade out; tickGroup removes the group once they are gone.
        run.state = 'stopping'; run.completed = true; run.groupStarted = true;
      } else if (fade > 0 && (run.g || run.layer)) {
        if (run.state === 'paused') this.resumeRun(run);
        run.state = 'stopping';
        run.completed = true;
        run.animate('gainMul', 0, fade, 'scurve');
        run.animate('visMul', 0, fade, 'linear', () => this.destroyRun(run));
        if (!run.layer) run.animate('gainMul', 0, fade, 'scurve', () => this.destroyRun(run));
      } else {
        this.destroyRun(run);
      }
    }

    destroyRun(run) {
      if (run.destroyed) return; // stop fade registers two onDone callbacks
      run.destroyed = true;
      if (run.mf) this.midiFileQuiet(run);
      if (this.runs.get(run.id) === run) this.runs.delete(run.id);
      for (const k of this.childRuns(run)) this.destroyRun(k);
      run.anims = [];
      const safe = (fn) => { try { fn(); } catch (e) { console.warn(e); } }; // one failing step must not skip the rest
      {
        safe(() => { if (run.vst && this.host.vst) this.host.vst.detach(run); });
        clearTimeout(run.swapTimer);
        safe(() => { if (run.el && run.el.pause) { run.el.pause(); run.el.removeAttribute('src'); run.el.load(); } });
        safe(() => { if (run.el2) { run.el2.pause(); run.el2.removeAttribute('src'); run.el2.load(); } });
        if (run.g) {
          safe(() => run.g.src.disconnect()); safe(() => { if (run.g.src2) run.g.src2.disconnect(); }); safe(() => run.g.fader.disconnect()); safe(() => { if (run.g.keySrc) run.g.keySrc.disconnect(); });
          // Effect processors (denoise, de-esser, sidechain) stop now instead of running on until garbage collection.
          for (const n of [run.g.dn, run.g.ds, run.g.sc]) if (n) { try { n.port.postMessage('stop'); } catch {} }
          // Cut every link of the cue's chain. Left connected, a stopped cue's filters / compressor / meter kept being
          // processed by the audio thread until garbage collection — measured: after many cues stopped at once,
          // 32 plain cues glitched ~700 times in 6 s; with this, 0.
          for (const v of Object.values(run.g)) if (v && v !== run.g.ctx && typeof v.disconnect === 'function') { try { v.disconnect(); } catch {} }
        }
        safe(() => { if (run.layer) run.layer.remove(); });
      }
      run.el = null; run.el2 = null; run.g = null; run.layer = null;
      this.host.onRunsChanged();
    }

    stopAll(fade = 0, except = null) {
      this.continues = [];
      for (const r of this.activeRuns()) if (r !== except && !r.parentRun) this.stopRun(r, fade);
      for (const r of this.activeRuns()) if (r !== except && r.state !== 'stopping') this.stopRun(r, fade);
      this.host.onRunsChanged();
    }

    hardStop() { this.panicUntil = 0; this.continues = []; for (const r of this.activeRuns()) this.destroyRun(r); this.host.onRunsChanged(); }

    panic() {
      // Killed with Esc: the most recent cue counts as done, so the next one becomes the standby.
      const latest = this.activeRuns().filter(r => !r.parentRun && !r.preview && !INSTANT.has(r.cue.type)).sort((a, b) => b.startedAt - a.startedAt)[0];
      // Esc / PANIC mode (header FADE / CUT button, Settings › General): Cut stops everything at once;
      // Fade fades everything out over the panic time, and a second press during the fade cuts.
      if (this.host.show.settings.escMode === 'cut' || now() < this.panicUntil || !this.runs.size) this.hardStop();
      else {
        const t = this.host.show.settings.panicTime ?? 1;
        this.panicUntil = now() + t;
        this.stopAll(t);
      }
      if (latest && !latest.finishedNotified) { latest.finishedNotified = true; this.host.cueFinished(latest); }
    }

    // MIDI File cue: the file is read and parsed by the host, then its messages go out as the run's clock passes them (so pause just works).
    startMidiFile(run) {
      const c = run.cue; run.mf = { events: null, i: 0 };
      if (!c.file || !c.midiPort || !this.host.midiFileLoad) { if (!c.file || !c.midiPort) this.host.toast(`MIDI File cue ${c.number || ''} "${c.name}": ${!c.file ? 'no file' : 'no MIDI port'}`, 'error'); this.complete(run); return; }
      this.host.midiFileLoad(c.file).then((r) => {
        if (run.destroyed || this.runs.get(run.id) !== run) return;
        if (!r || r.error) { this.host.toast(`MIDI File cue ${c.number || ''} "${c.name}": ${r ? r.error : 'could not read the file'}`, 'error'); this.complete(run); return; }
        run.mf.events = r.events; run.mf.duration = r.duration; run.mf.channels = r.channels; run.mf.t0 = run.actionTime;
        if (this.host.cuePropsChanged && c.duration !== r.duration) { c.duration = r.duration; this.host.cuePropsChanged(c.id, { duration: r.duration }); }
      });
    }
    tickMidiFile(run) {
      const m = run.mf; if (!m || !m.events || run.state !== 'running') return;
      const t = run.actionTime - m.t0;
      while (m.i < m.events.length && m.events[m.i].t <= t) this.host.midiSend(run.cue.midiPort, m.events[m.i++].bytes, run.cue);
      if (m.i >= m.events.length && t >= m.duration) this.complete(run);
    }
    // Timecode cue: sends MIDI Timecode (full frame, then quarter frames) from the run clock, so pause, stop and the time shown all agree.
    startTimecode(run) {
      const c = run.cue, T = window.Timecode, tc = T && T.parse(c.tcStart, c.tcRate), r = T && T.rateOf(c.tcRate);
      if (!c.midiPort || !tc || !r || !this.host.midiSend) { this.host.toast(`Timecode cue ${c.number || ''} "${c.name}": ${!c.midiPort ? 'no MIDI port' : 'bad start time or rate'}`, 'error'); this.complete(run); return; }
      run.tc = { start: T.toFrames(tc, c.tcRate), r, sent: 0 };
      this.host.midiSend(c.midiPort, T.fullFrame(run.tc.start, c.tcRate), c);
    }
    tickTimecode(run) {
      const m = run.tc, c = run.cue, T = window.Timecode; if (!m || run.state !== 'running') return;
      const t = run.actionTime, target = Math.floor(t * m.r.real * 4); // quarter frames due so far
      if (target - m.sent > 40) m.sent = target - 8; // a stall: do not burst; the next full set puts the receiver right
      for (; m.sent < target; m.sent++) {
        const set = Math.floor(m.sent / 8), piece = m.sent % 8;
        this.host.midiSend(c.midiPort, T.quarterFrames(m.start + 2 * set, c.tcRate)[piece], c);
      }
      if (c.duration > 0 && t >= c.duration) this.complete(run);
    }
    midiFileQuiet(run) { // no hanging notes after a stop or pause
      const m = run.mf; if (!m || !m.channels || !this.host.midiSend || !window.MidiFile) return;
      for (const b of window.MidiFile.quiet(m.channels)) this.host.midiSend(run.cue.midiPort, b, run.cue);
    }
    pauseRun(run) {
      if (run.state === 'paused' || run.state === 'stopping') return;
      if (run.mf) this.midiFileQuiet(run);
      run.prevState = run.state;
      run.state = 'paused';
      run.clock.pause();
      this.cancelSwap(run);
      if (run.el && run.el.pause) run.el.pause();
      for (const k of this.childRuns(run)) this.pauseRun(k);
    }
    resumeRun(run) {
      if (run.state !== 'paused') return;
      if (run.jog) { run.jog = false; this.host.markPlayed(run.cue); }
      run.state = run.prevState || 'running';
      run.clock.resume();
      if (run.el && run.el.play && run.state === 'running') run.el.play().catch(() => {});
      for (const k of this.childRuns(run)) this.resumeRun(k);
    }
    pause(cue) { const r = this.runs.get(cue.id); if (r) this.pauseRun(r); this.host.onRunsChanged(); }
    resume(cue) { const r = this.runs.get(cue.id); if (r) this.resumeRun(r); this.host.onRunsChanged(); }
    togglePause(cue) { const r = this.runs.get(cue.id); if (!r) return; r.state === 'paused' ? this.resumeRun(r) : this.pauseRun(r); this.host.onRunsChanged(); }
    pauseAll() { this.activeRuns().forEach(r => this.pauseRun(r)); this.host.onRunsChanged(); }
    resumeAll() { this.activeRuns().forEach(r => this.resumeRun(r)); this.host.onRunsChanged(); }
    togglePauseAll() {
      const runs = this.activeRuns();
      if (runs.some(r => r.state !== 'paused' && r.state !== 'holding')) this.pauseAll(); else this.resumeAll();
    }
    devamp(run) {
      run.devamped = true;
      if (run.el && run.el.loop) run.el.loop = false;
      for (const k of this.childRuns(run)) this.devamp(k);
    }

    onOutputClosed(outputId) {
      for (const r of this.activeRuns()) if (r.outputId === outputId && !r.destroyed) {
        console.error(`Output ${outputId} closed: stopped cue "${r.cue && r.cue.name}"`);
        this.host.toast(`Output window closed: stopped "${r.cue && r.cue.name}"`, 'error');
        this.destroyRun(r);
      }
    }

    // ---------- clock ----------
    tick() {
      this.updateSolo();
      for (const run of this.activeRuns()) {
        try { this.tickRun(run); run.tickErrors = 0; } catch (e) {
          // Isolate the failure so it can't starve the other runs. A transient throw is tolerated; ~100 ms of
          // consecutive errors ends the cue (complete, so Auto-follow / Link still fire; destroy if that throws too).
          if (!run.tickErrors) console.error(`tick failed for "${run.cue && run.cue.name}"`, e);
          if (++run.tickErrors < 20) continue;
          this.host.toast(`Cue "${run.cue && run.cue.name}" stopped after repeated errors`, 'error');
          try { this.complete(run); } catch (e2) { console.error(e2); }
          this.destroyRun(run);
        }
      }
      if (this.continues.length) {
        for (const c of [...this.continues]) {
          if (!c.clock.paused && c.clock.t >= c.due) {
            this.continues.splice(this.continues.indexOf(c), 1);
            try { this.continueNext(c.cue, c.parentRun, c.clock.t - c.due); } catch (e) { console.error('continue failed', e); }
          }
        }
      }
    }

    tickRun(run) {
      {
        if (!this.runs.has(run.id)) return;
        if (run.anims.length) {
          const t = run.clock.t; let geo = false;
          for (const a of [...run.anims]) {
            const p = clamp01((t - a.t0) / a.dur);
            run[a.prop] = a.from + (a.to - a.from) * (typeof a.curve === 'function' ? a.curve : (shapes[a.curve] || shapes.linear))(p);
            if (GEO.has(a.prop)) geo = true;
            if (p >= 1) { run.anims.splice(run.anims.indexOf(a), 1); try { a.onDone && a.onDone(); } catch (e) { console.error('anim onDone failed', e); } }
          }
          if (this.runs.get(run.id) === run) { this.applyLevels(run); if (geo && run.layer) this.applyDisplay(run); }
        }
        if (run.state === 'paused' || !this.runs.has(run.id)) return;
        if (run.state === 'prewait' && run.clock.t >= run.pw) { this.startAction(run); return; }
        switch (run.cue.type) {
          case 'video': case 'audio': this.tickMedia(run); this.tickAutomation(run); if (run.g && run.g.sc) this.linkKey(run); break;
          case 'image': case 'text': case 'timer': this.tickVisual(run); break;
          case 'midifile': this.tickMidiFile(run); break;
          case 'timecode': this.tickTimecode(run); break;
          case 'wait': if (run.state === 'running' && run.actionTime >= run.cue.duration) this.complete(run); break;
          case 'light': if (run.state === 'running' && run.actionTime >= run.cue.lightFade) this.complete(run); break;
          case 'fade': this.tickFade(run); break;
          case 'group': this.tickGroup(run); break;
        }
      }
    }
  }

  window.Engine = Engine;
})();
