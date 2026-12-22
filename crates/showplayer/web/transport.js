// Transport: GO, list-solo / handover, playhead, double-GO lockout, link-next, cue-finished, wall-clock triggers,
// LOOP ALL set and the OSC command dispatch. No DOM, no window.app: everything outside it goes through `host`.
// Step 1 of docs/process-split.md: it runs in the UI renderer today and can move next to the engine later.
//
// HOST interface (the App in the app; a fake in tests/engine-host.test.js):
//   data:   show {cues, carts, settings:{goLockout, ...}}, engine, outputs {setPatternAll(k), setBlack(on, fade), black},
//           listMultiplay (false = GO stops the other list cues), editLoop (EDIT LOOP: GO re-fires the standby cue),
//           cartViews [{cartId, sel, select(idx, {quiet})}]
//   calls:  toast(msg, kind)                        operator message
//           onPlayhead(id, select)                  UI follows the playhead (selection, redraw)
//           cartTrigger(b, cue, cv, idx, handover)  start a cart square by its click behaviour (cart modes are UI state)
//           resetPlayed()                           OSC /reset
//           timerAdd(cue, seconds)                  OSC /cue/{n}/timer/add
//           oscCartMode(cmd, arg)                   OSC /multiplay, /loopall (act on the cart or list on screen)
(function () {
  const M = window.Model;
  const ACTIONS = ['start', 'go', 'stop', 'pause', 'resume', 'devamp', 'select', 'load'];
  const now = () => performance.now() / 1000;

  class Transport {
    constructor(host) {
      this.host = host;
      this.playhead = null;
      this.lastGo = 0;
      this.lockoutToasted = false;
      this.loopAllCues = new Set(); // cue ids looped by LOOP ALL (cues on carts whose LOOP ALL is on)
      this.wallFired = {};
      this.lastHms = null;
    }
    get E() { return this.host.engine; }
    find(id) { return this.E.find(id); }
    nextAfter(cue) {
      let c = cue;
      while (c) {
        const n = this.E.nextSibling(c);
        if (n) return n;
        c = M.parentOf(this.host.show.cues, c.id);
      }
      return null;
    }

    // Other cues started from the list are stopped when list MULTIPLAY is off; returns the handover to use.
    listSolo(cue) {
      if (this.host.listMultiplay !== false) return null;
      const keep = new Set([cue.id, ...M.descendants(cue).map(d => d.id)]);
      let handover = null;
      for (const r of this.E.activeRuns()) if (!r.parentRun && r.cartId == null && !keep.has(r.id) && r.state !== 'stopping' && !r.handingOver) handover = this.handOff(r, handover);
      this.E.continues = this.E.continues.filter(c => keep.has(c.cue.id) || c.parentRun);
      return handover;
    }
    // A cue being stopped because another one starts (MULTIPLAY off): its Crossfade / Fade to black is used
    // for the first one; any other crossfading cue simply fades out.
    handOff(r, handover) {
      const h = this.E.handOver(r);
      if (!h) { this.E.stopRun(r, 0.05); return handover; }
      if (!handover) return h;
      if (h.kind === 'xfade') this.E.stopRun(r, h.d);
      return handover;
    }

    // "Link to next" (and the end-of-cue transitions): start what follows the cue — the next assigned square
    // of the same cart (if it was started from a cart), else the next cue in its list or group. With wrap,
    // the last one goes round to the first. ho = the transition to use. Returns the new run.
    linkNext(run, ho = null, wrap = true) {
      const E = this.E, H = this.host;
      run.linked = true;
      if (run.cartId != null) {
        const cart = H.show.carts.find(c => c.id === run.cartId);
        if (!cart) return null;
        const total = cart.cols * cart.rows;
        for (let s = 1; s <= total; s++) {
          if (!wrap && run.sqIdx + s >= total) return null;
          const idx = (run.sqIdx + s) % total, b = cart.buttons[idx], cue = b && this.find(b.cueId);
          if (!cue) continue;
          if (ho && E.isLive(cue)) return null; // already playing: leave it alone
          H.cartTrigger({ ...b, mode: 'retrigger' }, cue, { cart }, idx, ho);
          H.cartViews.filter(v => v.cartId === cart.id).forEach(v => v.select(idx, { quiet: true }));
          return E.runs.get(cue.id) || null;
        }
        return null;
      }
      const sib = M.siblings(H.show.cues, run.cue.id);
      const i = sib.findIndex(c => c.id === run.cue.id);
      const next = sib[i + 1] || (wrap ? sib[0] : null);
      if (!next || (ho && next === run.cue)) return null;
      if (ho && E.isLive(next)) return null;
      const r = E.fire(next, { parentRun: run.parentRun, restart: true, handover: ho });
      if (r && run.listNext !== undefined) { const after = this.nextAfter(next); r.listNext = after ? after.id : null; this.setPlayhead(r.listNext); }
      return r;
    }

    // A cue played to its end (or was killed with Esc): make the next cue the standby, ready for Space —
    // unless the operator has already chosen something else since it started.
    cueFinished(run) {
      const H = this.host;
      if (H.editLoop) return; // EDIT LOOP: the cue just played stays selected / standing by
      if (run.cartId != null) {
        const cart = H.show.carts.find(c => c.id === run.cartId);
        if (!cart) return;
        const views = H.cartViews.filter(v => v.cartId === run.cartId && (v.sel === run.sqIdx || v.sel == null));
        if (!views.length) return;
        for (let i = run.sqIdx + 1; i < cart.cols * cart.rows; i++) {
          const b = cart.buttons[i], c = b && this.find(b.cueId);
          if (c && !this.E.runs.has(c.id)) {
            views.forEach(v => v.select(i, { quiet: true }));
            this.playhead = c.id; H.onPlayhead(c.id, false);
            return;
          }
        }
        return;
      }
      if (run.listNext === undefined) return; // fired by a hotkey / OSC / another cue: leave the playhead alone
      if (this.playhead !== run.listNext && this.playhead !== run.id) return;
      let next = this.nextAfter(run.cue);
      while (next && this.E.runs.has(next.id)) next = this.nextAfter(next);
      this.setPlayhead(next ? next.id : null);
    }

    goLocked() {
      const locked = now() - this.lastGo < (this.host.show.settings.goLockout || 0);
      if (locked && !this.lockoutToasted) { this.lockoutToasted = true; this.host.toast('GO ignored (double-GO lockout)'); }
      if (!locked) this.lockoutToasted = false;
      return locked;
    }
    go() {
      if (this.goLocked()) return;
      this.lastGo = now();
      const cue = this.find(this.playhead);
      if (!cue) return;
      if (this.host.editLoop) { const ho0 = this.listSolo(cue); const r0 = this.E.fire(cue, { restart: true, handover: ho0 }); if (r0) r0.editLoop = true; return; } // stay on this cue
      const next = this.nextAfter(cue);
      this.setPlayhead(next ? next.id : null);
      const ho = this.listSolo(cue);
      const r = this.E.fire(cue, { handover: ho });
      if (r) r.listNext = this.playhead; // its end (or Esc) re-confirms the next cue as standby
    }
    setPlayhead(id, select = true) {
      this.playhead = id;
      this.host.onPlayhead(id, select);
    }
    movePlayhead(dir) {
      const flat = M.flatten(this.host.show.cues);
      if (!flat.length) return;
      let i = flat.findIndex(r => r.cue.id === this.playhead);
      i = i < 0 ? (dir > 0 ? 0 : flat.length - 1) : Math.max(0, Math.min(flat.length - 1, i + dir));
      this.setPlayhead(flat[i].cue.id);
    }
    findByNumber(num) {
      const s = String(num).trim();
      let r = null;
      M.walk(this.host.show.cues, c => { if (c.number !== '' && (c.number === s || (!isNaN(parseFloat(s)) && parseFloat(c.number) === parseFloat(s) && String(parseFloat(c.number)) === c.number))) { r = c; return false; } });
      return r;
    }
    fireByNumber(num, action = 'start', extra = null) {
      const cue = this.findByNumber(num);
      if (!cue) { this.host.toast(`No cue numbered ${num}`, 'error'); return; }
      this.applyAction(cue, action, extra);
    }
    // /cue/<pattern|playhead>/<action> and /cue_id/<id>/<action>: the action goes to every cue the address names (stage 2a).
    // /cue/<x>/<property> with a value changes it (only when main says writes are allowed); without a value it is a query,
    // answered with one /reply/... message per cue to the sender (stage 2b).
    propAction(kind, value, prop, args, write, from) {
      const H = this.host, P = window.OscProps;
      const cues = window.OscAddr.resolve(kind, value, { cues: H.show.cues, playhead: this.playhead });
      const reply = (addr, body) => { if (from && H.oscReply) H.oscReply(from, '/reply' + addr, [JSON.stringify(body)]); };
      const base = kind === 'id' ? `/cue_id/${value}` : kind === 'playhead' ? '/cue/playhead' : `/cue/${value}`;
      if (!args.length) { // query
        if (!cues.length) return reply(`${base}/${prop}`, { address: `${base}/${prop}`, status: 'error', data: 'no cue' });
        for (const c of cues) { const a = c.number !== '' ? `/cue/${c.number}/${prop}` : `/cue_id/${c.id}/${prop}`; reply(a, { address: a, status: 'ok', data: P.read(c, prop) }); }
        return;
      }
      if (!write) { console.warn('OSC: property writes are off (Settings > OSC), ignored:', base, prop); H.toast('OSC tried to change a cue, but writes are off (Settings > OSC)', 'error'); return; }
      const w = P.write(prop, args[0]);
      if (w.error) { console.warn('OSC:', w.error); reply(`${base}/${prop}`, { address: `${base}/${prop}`, status: 'error', data: w.error }); return; }
      for (const c of cues) { Object.assign(c, w.props); if (H.cuePropsChanged) H.cuePropsChanged(c.id, w.props); }
    }
    fireByAddress(kind, value, action, extra) {
      const cues = window.OscAddr.resolve(kind, value, { cues: this.host.show.cues, playhead: this.playhead });
      if (!cues.length) { console.log('OSC: no cue matches', kind, value); return; }
      for (const c of cues) this.applyAction(c, action, extra);
    }
    applyAction(cue, action, extra = null) {
      const E = this.E;
      switch (action) {
        case 'start': case 'go': E.fire(cue); break;
        case 'stop': E.stop(cue); break;
        case 'pause': E.togglePause(cue); break;
        case 'resume': E.resume(cue); break;
        case 'devamp': { const r = E.runs.get(cue.id); if (r) E.devamp(r); break; }
        case 'select': case 'load': this.setPlayhead(cue.id); break;
        // Timer cues: /cue/{n}/timer/add <seconds> (negative takes time off) · /cue/{n}/timer/restart
        case 'timer/add': if (cue.type === 'timer') this.host.timerAdd(cue, Number(extra) || 0); break;
        case 'timer/restart': if (cue.type === 'timer') E.restartTimer(cue); break;
      }
    }
    goFromNumber(num) {
      const cue = this.findByNumber(num);
      if (!cue) { this.host.toast(`No cue numbered ${num}`, 'error'); return; }
      if (this.goLocked()) return; // don't move the playhead for a GO that will be dropped
      this.setPlayhead(cue.id);
      this.go();
    }

    // Wall-clock triggers: call about once a second with the current Date; fires each cue once per matching second.
    wallClockTick(d = new Date()) {
      const hms = d.toTimeString().slice(0, 8);
      if (hms === this.lastHms) return hms;
      this.lastHms = hms;
      const day = d.toDateString();
      M.walk(this.host.show.cues, c => {
        if (c.wallClockOn && c.wallClock) {
          const target = c.wallClock.length === 5 ? c.wallClock + ':00' : c.wallClock;
          if (target === hms && this.wallFired[c.id] !== day + hms) { this.wallFired[c.id] = day + hms; this.E.fire(c); }
        }
      });
      return hms;
    }

    handleOsc({ address, args, write = false, from = '' }) {
      const H = this.host, E = this.E;
      const parts = address.replace(/^\/(showplayer|flashback)/i, '').split('/').filter(Boolean);
      const cmd = (parts[0] || '').toLowerCase();
      const arg = args.length ? args[0] : null;
      switch (cmd) {
        case 'go': arg != null && arg !== '' ? this.goFromNumber(arg) : this.go(); break;
        case 'stop': case 'stopall': arg != null ? this.fireByNumber(arg, 'stop') : E.stopAll(0); break;
        case 'panic': E.panic(); break;
        case 'hardstop': E.hardStop(); break;
        case 'pause': case 'pauseall': arg != null ? this.fireByNumber(arg, 'pause') : E.pauseAll(); break;
        case 'resume': case 'resumeall': E.resumeAll(); break;
        case 'togglepause': E.togglePauseAll(); break;
        case 'reset': H.resetPlayed(); break;
        case 'pattern': H.outputs.setPatternAll(arg == null || arg === 0 || /^(off|0|)$/i.test(String(arg)) ? '' : String(arg).toLowerCase()); break;
        case 'blackout': case 'black': H.outputs.setBlack(arg == null ? !H.outputs.black : !!Number(arg), args.length > 1 ? Number(args[1]) || 0 : 0.5); break;
        case 'multiplay': case 'loopall': H.oscCartMode(cmd, arg); break; // act on the cart / list currently shown (UI state)
        case 'next': case 'down': this.movePlayhead(1); break;
        case 'prev': case 'previous': case 'up': this.movePlayhead(-1); break;
        case 'select': case 'playhead': if (arg != null) this.fireByNumber(arg, 'select'); break;
        case 'devamp': if (arg != null) this.fireByNumber(arg, 'devamp'); break;
        case 'cue': {
          if (parts.length === 2 && ACTIONS.includes(parts[1].toLowerCase()) && arg != null) this.fireByNumber(arg, parts[1].toLowerCase());
          else if (parts[1]) {
            const id = decodeURIComponent(parts[1]), act = parts.slice(2).join('/').toLowerCase() || 'start', prop = parts.slice(2).join('/');
            if (window.OscProps && window.OscProps.has(prop)) this.propAction(id.toLowerCase() === 'playhead' ? 'playhead' : 'number', id, prop, args, write, from);
            else if (id.toLowerCase() === 'playhead') this.fireByAddress('playhead', '', act, arg);
            else if (window.OscAddr && window.OscAddr.HAS_PATTERN.test(id)) this.fireByAddress('number', id, act, arg);
            else this.fireByNumber(id, act, arg); // a plain number: exactly as before (numeric match, "No cue" toast)
          }
          break;
        }
        case 'cue_id': if (parts[1] && window.OscProps && window.OscProps.has(parts.slice(2).join('/'))) this.propAction('id', decodeURIComponent(parts[1]), parts.slice(2).join('/'), args, write, from); else if (parts[1]) this.fireByAddress('id', decodeURIComponent(parts[1]), parts.slice(2).join('/').toLowerCase() || 'start', arg); break;
        default: console.log('Unknown OSC', address, args);
      }
    }
  }

  window.Transport = Transport;
})();
