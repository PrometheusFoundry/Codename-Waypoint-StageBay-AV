// Playback command entry point (step 2b of docs/process-split.md). Every UI -> engine control call is
// `exec({op, args})`: args are plain JSON (cue ids, numbers, flags), never cue / Run objects, so step 3 only swaps the
// transport under it. The UI owns the show document; the playback side holds a replica (`host.show`) set by show:replace
// and changed by show:patch. In one process the replica is the same object, so those writes are idempotent.
//
// HOST (the App; a fake in tests): engine, tr (Transport), show, cartModes {id:{multiplay}}, listMultiplay, editLoop, onRunsChanged().
(function () {
  const M = window.Model;
  const FIRE = ['restart', 'startAt', 'startPaused', 'noContinue', 'jog', 'preview']; // the JSON-safe fire() options
  const pick = (o) => { const r = {}; for (const k of FIRE) if (o && o[k] !== undefined) r[k] = o[k]; return r; };

  class PbCmd {
    constructor(host) { this.host = host; this.rev = 0; }
    get E() { return this.host.engine; }
    get tr() { return this.host.tr; }
    cue(id) { return id == null ? null : this.E.find(id); }

    exec(msg) {
      const op = msg && msg.op, fn = typeof op === 'string' && Object.hasOwn(OPS, op) ? OPS[op] : null;
      if (!fn) { console.error('pbcmd: unknown op', op); return undefined; }
      try { return fn.call(this, (msg && msg.args) || {}); } catch (e) {
        console.error('pbcmd:', op, e);
        if (op === 'panic') try { this.E.hardStop(); } catch (e2) { console.error('pbcmd: panic fallback', e2); } // panic must always stop something
        if (LOUD.includes(op)) try { this.host.toast(`${op} failed: ${e.message}`, 'error'); } catch {}
        return undefined;
      }
    }

    // Start a cart square by its click behaviour. MULTIPLAY off (replicated in host.cartModes): starting stops the
    // cart's other cues, using their Crossfade / Fade to black as the handover. Playback-internal (also the host seam
    // of Transport.linkNext, which passes a handover holding a Run).
    cartTrigger(b, cue, cart, idx, handover = null) {
      const E = this.E, run = E.runs.get(cue.id), live = run && run.state !== 'stopping', mode = (b && b.mode) || 'toggle';
      const starting = mode === 'retrigger' || !live;
      if (starting && cart && !((this.host.cartModes || {})[cart.id] || {}).multiplay) {
        const same = new Set(Object.values(cart.buttons).map(x => x.cueId).filter(id => this.cue(id)));
        const keep = new Set([cue.id, ...M.descendants(cue).map(d => d.id)]);
        for (const r of E.activeRuns()) if (!keep.has(r.id) && !r.parentRun && same.has(r.id) && !r.handingOver) handover = this.tr.handOff(r, handover);
        E.continues = E.continues.filter(c => keep.has(c.cue.id) || !same.has(c.cue.id));
      }
      switch (mode) {
        case 'retrigger': E.fire(cue, { restart: true, handover }); break;
        case 'pause': live ? E.togglePause(cue) : E.fire(cue, { handover }); break;
        default:
          if (live) run.state === 'paused' ? E.resume(cue) : E.stop(cue, cue.fadeOut || 0);
          else E.fire(cue, { handover });
      }
      const nr = E.runs.get(cue.id);
      if (nr && starting && cart && idx != null) { nr.cartId = cart.id; nr.sqIdx = idx; } // finishing it selects the next square
      this.host.onRunsChanged();
    }
  }

  // Each op: (args) with this = PbCmd. A missing cue is a quiet no-op (it may have been deleted meanwhile).
  const LOUD = ['go', 'panic', 'hardStop', 'stop', 'fire']; // failures the operator must see
  const on = (name) => function (a) { const c = this.cue(a.id); return c ? this.E[name](c) : false; };
  const OPS = {
    go() { this.tr.go(); },
    fireByNumber(a) { this.tr.fireByNumber(a.num, a.action, a.extra); },
    osc(a) { this.tr.handleOsc({ address: a.address, args: a.args || [], write: a.write === true, from: typeof a.from === 'string' ? a.from : '' }); },
    goNum(a) { this.tr.goFromNumber(a.num); },
    setPlayhead(a) { this.tr.setPlayhead(a.id ?? null, a.select !== false); },
    movePlayhead(a) { this.tr.movePlayhead(a.dir); },
    // fire {id, opts, solo:'ho'|'only', listNext}: solo = list MULTIPLAY handling ('ho' passes its handover on, 'only' just stops the others)
    fire(a) {
      const c = this.cue(a.id); if (!c) return false;
      const o = pick(a.opts), ho = a.solo ? this.tr.listSolo(c) : null;
      if (a.solo === 'ho') o.handover = ho;
      const r = this.E.fire(c, o);
      if (r && a.listNext) r.listNext = this.tr.playhead; // its end moves the standby to the next cue
      return !!r;
    },
    fireOrResume(a) { // list hotkey: resume if paused, else GO that cue
      const c = this.cue(a.id); if (!c) return false;
      const live = this.E.runs.get(c.id);
      if (live && live.state === 'paused') this.E.resume(c); else this.E.fire(c, { handover: this.tr.listSolo(c) });
      return true;
    },
    cartTrigger(a) {
      const c = this.cue(a.cueId), cart = (this.host.show.carts || []).find(x => x.id === a.cartId) || null; if (!c) return false;
      this.cartTrigger({ ...(cart && cart.buttons[a.idx]), ...(a.mode ? { mode: a.mode } : {}) }, c, cart, a.idx);
      return true;
    },
    stop(a) { const c = this.cue(a.id); if (c) this.E.stop(c, a.fade || 0); },
    stopAll(a) { this.E.stopAll(a.fade || 0); },
    hardStop() { this.E.hardStop(); },
    panic() { this.E.panic(); },
    pause: on('pause'), resume: on('resume'), togglePause: on('togglePause'),
    pauseAll() { this.E.pauseAll(); }, resumeAll() { this.E.resumeAll(); }, togglePauseAll() { this.E.togglePauseAll(); },
    seekTo(a) { const c = this.cue(a.id); return c ? this.E.seekTo(c, a.t) : false; },
    seekOrFire(a) { const c = this.cue(a.id); if (c && !this.E.seekTo(c, a.t)) this.E.fire(c, { ...pick(a.opts), startAt: a.t }); },
    fileTime(a) { const c = this.cue(a.id); return c ? this.E.fileTime(c) : null; }, // synchronous read, single-process only: the split UI uses the waveform's interpolated cursor
    // Waveform frame step: from the live position (or the cursor when idle) by n frames; returns the new time.
    stepFrame(a) {
      const c = this.cue(a.id); if (!c) return null;
      const fps = a.fps, run = this.E.runs.get(c.id);
      const base = run && run.el ? run.el.currentTime : a.cursor;
      return OPS.stepTo.call(this, { id: a.id, t: Math.max(0, Math.min(a.dur - 0.5 / fps, (Math.floor(base * fps + 1e-3) + a.n + 0.5) / fps)) }); // middle of the frame: always lands on it
    },
    // Go to frame time t: seek a loaded cue (paused), or load it paused there. The UI computes t from its own cursor.
    stepTo(a) {
      const c = this.cue(a.id); if (!c) return null;
      const run = this.E.runs.get(c.id);
      if (run && run.el) { this.E.seekTo(c, a.t); if (run.state === 'running') this.E.pause(c); }
      else this.E.fire(c, { startAt: a.t, startPaused: true, noContinue: true, jog: true });
      return a.t;
    },
    playPause(a) {
      const c = this.cue(a.id); if (!c) return;
      const run = this.E.runs.get(c.id);
      if (run && run.state !== 'stopping') this.E.togglePause(c); else this.E.fire(c, { startAt: a.startAt });
    },
    liveUpdate: on('liveUpdate'), restartTimer: on('restartTimer'),
    adjustTimer(a) { const c = this.cue(a.id); return c ? this.E.adjustTimer(c, a.secs) : false; },
    syncPreloads(a) { this.E.syncPreloads((a.ids || []).map(id => this.cue(id))); },
    loopAll(a) { this.tr.loopAllCues = new Set(a.ids || []); this.E.applyLoopAll(); },
    modes(a) { for (const k of ['listMultiplay', 'editLoop', 'cartModes']) if (a[k] !== undefined) this.host[k] = a[k]; },
    // Undo restored the cue objects: running cues re-attach to them.
    rebindRuns() { for (const r of this.E.activeRuns()) { const n = this.cue(r.id); if (n) { r.cue = n; this.E.liveUpdate(n); } } },
    // ---- show document replica ----
    'show:replace'(a) { if (!Number.isInteger(a.rev) || a.rev < this.rev) return false; this.rev = a.rev; this.host.show = a.show; return true; },
    // changes: [{id, props}] — cue field writes by id, then liveUpdate (what editMany / undo do on the UI copy)
    'show:patch'(a) {
      const touched = new Set();
      for (const ch of a.changes || []) { const c = this.cue(ch.id); if (c) { Object.assign(c, ch.props); touched.add(c); } }
      for (const c of touched) this.E.liveUpdate(c);
      return touched.size;
    },
  };

  window.PbCmd = PbCmd;
})();
