// Playback window (step 3 of docs/process-split.md): a hidden renderer that owns the engine, transport, outputs and audio.
// The UI window owns the show document; this side holds a replica (set by show:replace, changed by show:patch / show:meta)
// and is authoritative for runtime state, which it streams to the UI as snapshots plus discrete events (see pbproxy.js).
// OSC messages and output-window keys land here directly, so GO / Panic keep working while the UI is dead or reloading.
(function () {
  const OUT = new Set(['ensure', 'place', 'openAll', 'closeAll', 'close', 'identify', 'applyBg', 'setBlack', 'setPattern', 'setPatternAll', 'applyPin', 'editPin', 'resetPin']);

  class Playback {
    constructor() {
      this.show = { cues: [], carts: [], settings: { outputs: [{ id: 'main', name: 'Main Output', mode: 'window', displayId: '' }], goLockout: 0.3, panicTime: 1, sampleRate: 48000 } };
      this.hasShow = false; this.missing = new Set(); this.cartModes = {}; this.listMultiplay = true; this.editLoop = false;
      this.cartViews = []; this.lostSinks = []; this.displayIds = null;
      this.port = null; this.epoch = 0; this.ack = 0; this.changed = false; this.flushT = 0; this.reqSeq = 0; this.waiters = new Map();
      this.media = { info: new Map(), warnPlayback: (c) => this.emit('warn', { id: c.id }) };
      this.isPlayback = true; this.inspector = { tab: '', render() {} }; // (VstHost pokes at the inspector)
      this.tr = new Transport(this);
      this.engine = new Engine(this);
      this.lights = new Lights();
      this.pbc = new PbCmd(this);
      this.outputs = new OutputManager(this);
      this.vst = new VstHost(this); // audio half only: attach / detach / host-exit. Loading chains is the UI's job (its panel owns the slot list).
      this.vst.ensure = (cue) => this.ask('vstEnsure', cue.id);
      window.addEventListener('message', (e) => { if (e.source !== window) return; const i = e.data && e.data.spPbPort; if (i && e.ports[0]) this.link(e.ports[0], i.epoch); });
      sp.on('osc:message', (m) => this.pbc.exec({ op: 'osc', args: { address: m.address, args: m.args, write: m.write, from: m.from } }));
      sp.on('displays:changed', () => this.displaysChanged());
      sp.listDisplays().then(d => { this.displayIds = new Set(d.map(x => x.id)); });
      window.onAudioSinkFail = () => this.audioCheck();
      navigator.mediaDevices.addEventListener('devicechange', () => { this.refreshDevices(); this.audioCheck(); });
      this.refreshDevices();
      setInterval(() => this.push(), 33);
      setInterval(() => this.tr.wallClockTick(), 250);
      this.midi = { cfg: null, access: null, capture: false }; this.mtc = new Timecode.MtcReader();
      sp.midiGet().then(c => this.setMidi(c)).catch(() => {});
      sp.on('midi:config', (c) => this.setMidi(c));
      setInterval(() => sp.pbBeat(), 500); // main's freeze watchdog
      this.fb = new Feedback(); // OSC feedback lives here so Companion stays live while the UI is down
      setInterval(() => this.sendFeedback(), 250);
      setInterval(() => this.lightTick(), 33); // 30 Hz while fading, once a second otherwise (Lights.tick decides)
    }

    // MIDI in (stage 2d): while enabled, every input port feeds MidiMap; a hit goes through the same OSC dispatch as network messages.
    setMidi(cfg) {
      this.midi.cfg = cfg;
      this.ensureMidi().then(() => this.bindMidi()).catch(() => {});
    }
    // Asking for access does not open any port: inputs are only listened to while MIDI input is enabled, outputs are used by MIDI cues.
    ensureMidi() {
      if (this.midi.access) return Promise.resolve(this.midi.access);
      if (this.midi.pending) return this.midi.pending;
      if (!navigator.requestMIDIAccess) return Promise.reject(new Error('MIDI is not available in this build'));
      this.midi.pending = navigator.requestMIDIAccess({ sysex: true }).then((a) => { this.midi.access = a; a.onstatechange = () => this.bindMidi(); this.banner('midi', ''); return a; })
        .catch((e) => { this.midi.pending = null; this.banner('midi', 'MIDI could not be opened: ' + e.message); throw e; });
      return this.midi.pending;
    }
    // Network cue: main does the sending (and the checks); a refusal or failure is shown to the operator.
    async netSend(spec, cue) {
      const r = await sp.netSend(spec).catch((e) => ({ error: e.message }));
      if (r && r.error) this.toast(`Network cue ${cue && cue.number || ''} "${cue && cue.name || ''}": ${r.error}`, 'error');
    }
    // Script cue (stage 9b): see src/scriptworker.js for the layers. Off unless Settings turns it on; the worker is ended after 1 second.
    async scriptRun(c) {
      const name = `Script cue ${c.number || ''} "${c.name || ''}"`;
      const st = await sp.scriptGet().catch(() => ({ enabled: false }));
      if (!st || st.enabled !== true) { this.toast(`${name}: script cues are off (Settings > OSC > Run script cues)`, 'error'); return; }
      const code = String(c.scriptCode || '');
      if (code.length > 20000) { this.toast(`${name}: script is longer than 20000 characters`, 'error'); return; }
      let w; try { w = new Worker('scriptworker.js'); } catch (e) { this.toast(`${name}: could not start (${e.message})`, 'error'); return; }
      let cmds = 0, logs = 0, over = 0, done = false;
      const end = () => { if (!done) { done = true; clearTimeout(timer); w.terminate(); } };
      const timer = setTimeout(() => { if (!done) { end(); this.toast(`${name}: stopped after 1 second`, 'error'); } }, 1000);
      w.onmessage = (e) => {
        const m = e.data; if (done || !m || typeof m !== 'object') return;
        if (m.t === 'cmd' && ['start', 'stop', 'arm', 'disarm'].includes(m.op) && typeof m.ref === 'string' && m.ref.length > 0 && m.ref.length <= 100) {
          if (++cmds > 100) { if (!over++) this.toast(`${name}: more than 100 commands, the rest were ignored`, 'error'); return; }
          this.scriptCmd(m.op, m.ref);
        } else if (m.t === 'log' && typeof m.text === 'string') { if (++logs <= 20) this.toast(`${name}: ${m.text.slice(0, 200)}`, 'ok'); }
        else if (m.t === 'error') { this.toast(`${name}: ${String(m.message).slice(0, 200)}`, 'error'); end(); }
        else if (m.t === 'done') end();
      };
      w.onerror = (e) => { this.toast(`${name}: script error`, 'error'); end(); };
      w.postMessage({ code, cue: { number: c.number, name: c.name } });
    }
    scriptCmd(op, ref) {
      if (op === 'arm' || op === 'disarm') this.tr.propAction('number', ref, 'armed', [op === 'arm' ? 1 : 0], true, '');
      else this.tr.fireByNumber(ref, op);
    }
    // Light cue (stage 9a): update the level state; frames go out from the 30 Hz timer below.
    lightSet(c) {
      // Plain channel numbers go to the cue's own universe; fixture names from the patch (stage 9d) go to the fixture's universe. Any error: nothing is applied.
      const own = { protocol: c.lightProtocol === 'artnet' ? 'artnet' : 'sacn', universe: Math.round(+c.lightUniverse || 0), host: String(c.lightHost || '').trim() };
      const r = window.LightPatch.resolve(c.lightChannels, this.show.settings.lightPatch, own);
      if (r.error) { this.toast(`Light cue ${c.number || ''} "${c.name || ''}": ${r.error}`, 'error'); return; }
      const now = performance.now() / 1000;
      for (const g of r.groups) this.lights.apply(g.spec, g.map, Math.max(0, +c.lightFade || 0), now, c.lightBlackout === true);
    }
    lightTick() {
      this.lightReport();
      for (const f of this.lights.tick(performance.now() / 1000)) sp.dmxSend(f).then(res => { if (res && res.error) this.lightErr(res.error); }).catch(() => {});
    }
    lightErr(msg) { this._lightErr = { msg, at: Date.now() }; const now = Date.now(); if (now - (this._lightErrAt || 0) > 10000) { this._lightErrAt = now; this.toast('Lighting: ' + msg, 'error'); } }
    // Dashboard feed (stage 9d): at most 4 times a second, and only when the levels, a fade or the last send error changed.
    lightReport(now = Date.now()) {
      if (now - (this._lightRep || 0) < 250) return; this._lightRep = now;
      const snap = this.lights.snapshot(), err = this._lightErr && now - this._lightErr.at < 30000 ? this._lightErr.msg : '', sig = JSON.stringify([snap, err]);
      if (sig !== this._lightSig) { this._lightSig = sig; this.emit('lights', { universes: snap, err }); }
    }
    // MIDI File cue: read the file through main, parse it, hand the timed messages to the engine.
    async midiFileLoad(file) {
      const r = await sp.readMedia(file).catch((e) => ({ error: e.message }));
      if (!r || r.error) return { error: r ? r.error : 'could not read the file' };
      return MidiFile.parse(new Uint8Array(r.data));
    }
    // MIDI cue: send bytes out of the named port. The port is looked up each time, so a device that was replugged still works.
    async midiSend(port, bytes) {
      try {
        const a = await this.ensureMidi(), out = [...a.outputs.values()].find(o => o.name === port);
        if (!out) { this.toast(`MIDI port "${port}" not found`, 'error'); return; }
        out.send(bytes);
      } catch (e) { this.toast('MIDI send failed: ' + e.message, 'error'); }
    }
    bindMidi() {
      const a = this.midi.access; if (!a) return;
      const on = this.midi.cfg && this.midi.cfg.enabled, names = [];
      for (const i of a.inputs.values()) { i.onmidimessage = on ? (e) => this.onMidi(e.data) : null; names.push(i.name); }
      this.sendMidiPorts();
    }
    sendMidiPorts() { const a = this.midi.access; if (a) this.emit('midiPorts', { names: [...a.inputs.values()].map(i => i.name), outputs: [...a.outputs.values()].map(o => o.name), on: !!(this.midi.cfg && this.midi.cfg.enabled) }); }
    // MIDI Timecode in: remember where the clock is, tell the UI (4 times a second at most), start cues whose time the clock just passed.
    onTimecode(t) {
      if (!t) return;
      const now = performance.now(), prev = this.tcFrames !== undefined && now - this.tcAt < 1000 && this.tcRate === t.rate ? this.tcFrames : NaN;
      this.tcFrames = t.frames; this.tcRate = t.rate; this.tcAt = now;
      if (!this.tcEmit || now - this.tcEmit > 250) { this.tcEmit = now; this.emit('tc', { text: Timecode.format(t.tc, t.rate), rate: t.rate }); }
      const flat = []; Model.walk(this.show.cues, c => { flat.push(c); });
      for (const c of flat) {
        if (c.tcTrigOn !== true) continue;
        const at = Timecode.parse(c.tcTrigAt, t.rate); if (!at) continue;
        if (Timecode.crossed(prev, t.frames, Timecode.toFrames(at, t.rate), 10)) this.pbc.exec({ op: 'osc', args: { address: `/cue_id/${c.id}/start`, args: [], write: false, from: '' } });
      }
    }
    onMidi(data) {
      const msg = MidiMap.decode(data);
      if (this.midi.capture && msg && ['noteon', 'cc', 'pc'].includes(msg.kind)) { this.midi.capture = false; this.emit('midiCaptured', { kind: msg.kind, channel: msg.channel, b1: msg.b1, b2: msg.b2 }); return; }
      this.onTimecode(this.mtc.feed(data));
      if (!msg) return; // timecode quarter frames and other clock bytes: nothing more to do
      const flat = []; Model.walk(this.show.cues, c => { flat.push(c); });
      for (const id of MidiMap.cueTriggers(flat, msg, (this.midi.cfg && this.midi.cfg.listenChannel) || 'any')) this.pbc.exec({ op: 'osc', args: { address: `/cue_id/${id}/start`, args: [], write: false, from: '' } });
      for (const m of MidiMap.midiToOsc(data, this.midi.cfg || {})) this.pbc.exec({ op: 'osc', args: { address: m.address, args: m.args, write: false, from: '' } });
    }
    sendFeedback() {
      try {
        const snap = this.engine.state(), msgs = this.fb.messages(snap, this.tr.playhead ? this.engine.find(this.tr.playhead) : null, this.outputs.black, snap.at != null ? snap.at : performance.now() / 1000);
        if (msgs.length) sp.oscFeedback(msgs);
      } catch (e) { console.error('feedback', e); }
    }

    // ---------- link to the UI ----------
    link(port, epoch) {
      if (this.port) try { this.port.close(); } catch {}
      this.port = port; this.epoch = epoch; this.ack = 0; this.pbc.rev = 0; // show revisions count per epoch
      port.onmessage = (m) => this.onMsg(m.data);
    }
    emit(kind, data = {}) { if (this.port) try { this.port.postMessage({ type: 'ev', epoch: this.epoch, kind, ...data }); } catch (e) { console.error('emit', kind, e); } }
    push(changed) {
      if (!this.port) return;
      try { this.port.postMessage({ type: 'state', epoch: this.epoch, ack: this.ack, changed: !!(changed || this.changed), snap: this.engine.state() }); this.changed = false; } catch (e) { console.error('state push', e); }
    }
    // A request to the UI that it answers with a vstReady command (or times out).
    ask(kind, id) {
      return new Promise((res) => { const req = ++this.reqSeq; this.waiters.set(req, res); this.emit(kind, { req, id }); setTimeout(() => { if (this.waiters.delete(req)) res(); }, 4000); });
    }
    onMsg(d) {
      if (!d || d.epoch !== this.epoch) return;
      this.ack = d.seq;
      if (d.op === 'hello') {
        let show = null; try { if (this.hasShow) show = structuredClone(this.show); } catch (e) { console.error('hello: show not cloneable', e); }
        if (this.port) this.port.postMessage({ type: 'hello', epoch: this.epoch, hasShow: !!show, show, playhead: this.tr.playhead, runs: this.engine.runs.size, modes: { listMultiplay: this.listMultiplay, editLoop: this.editLoop, cartModes: this.cartModes }, loopAll: [...this.tr.loopAllCues] });
        this.push(true); this.sendMidiPorts();
        return;
      }
      const X = Object.hasOwn(EXTRA, d.op) ? EXTRA[d.op] : null;
      if (!X) { this.pbc.exec({ op: d.op, args: d.args || {} }); return; }
      try { X.call(this, d.args || {}); } catch (e) { console.error('playback:', d.op, e); }
    }

    // ---------- host interface (engine / transport / outputs / vst) ----------
    get playhead() { return this.tr.playhead; }
    get loopAllCues() { return this.tr.loopAllCues; }
    setPlayhead(id, select = true) { this.tr.setPlayhead(id, select); }
    onPlayhead(id, select) { this.emit('playhead', { id, select }); }
    onRunsChanged() { this.changed = true; if (!this.flushT) this.flushT = setTimeout(() => { this.flushT = 0; this.push(); }, 0); }
    markPlayed(c) { this.emit('played', { id: c.id }); }
    cuePropsChanged(id, props) { this.emit('cueProps', { id, props }); }
    oscReply(to, address, args) { sp.oscReply(to, address, args); }
    armChanged(ids, on) { this.emit('armed', { ids, on }); }
    targetChanged(id, nt) { this.emit('targetChanged', { id, nt }); }
    unplayed(ids) { this.emit('unplayed', { ids }); }
    onOutputClosed(id) { this.engine.onOutputClosed(id); this.onRunsChanged(); }
    renderOutputsBadge() { this.onRunsChanged(); }
    renderBlack() { this.onRunsChanged(); }
    linkNext(r, ho, wrap) { return this.tr.linkNext(r, ho, wrap); }
    cueFinished(r) { this.tr.cueFinished(r); }
    cartTrigger(b, cue, cv, idx, ho) { this.pbc.cartTrigger(b, cue, cv.cart, idx, ho); }
    toast(msg, level = '') { this.emit('toast', { msg, level }); }
    banner(key, msg) { this.emit('banner', { key, msg }); }
    resetPlayed() { this.emit('resetPlayed'); }
    oscCartMode(cmd, arg) { this.emit('oscCartMode', { cmd, arg }); } // MULTIPLAY / LOOP ALL of the cart or list on the UI's screen
    timerAdd(cue, secs) { if (this.engine.adjustTimer(cue, secs) === false && cue.timerMode === 'down') this.emit('timerFrom', { id: cue.id, secs }); } // not running: the UI edits the start value
    // Corner-pin edits (drag, arrows, reset) change the replica's output defs: hand them to the UI, which owns the document.
    markDirty() { this.emit('pin', { outs: this.show.settings.outputs.map(o => ({ id: o.id, pin: o.pin })) }); }
    // Output window keys: just GO and Panic. Cue hotkeys and the rest are on the operator's keyboard (UI).
    onKeyDown(e) {
      if (e.key === 'Escape') { e.preventDefault(); this.pbc.exec({ op: 'panic' }); }
      else if (e.key === ' ') { e.preventDefault(); this.pbc.exec({ op: 'go' }); }
    }

    // ---------- displays and audio devices (moved here from the UI) ----------
    async displaysChanged() {
      this.toast('Display configuration changed');
      const now = new Set((await sp.listDisplays()).map(d => d.id)), was = this.displayIds;
      this.displayIds = now;
      const keep = this.engine.runs.size > 0;
      for (const o of this.show.settings.outputs) {
        const gone = !!o.displayId && !now.has(o.displayId);
        if (was && (!o.displayId || (was.has(o.displayId) && now.has(o.displayId)))) continue; // unchanged: don't blink it
        const r = await this.outputs.place(o.id, keep);
        this.banner('disp:' + o.id, r === 'missing' || (gone && keep) ? `Output ${o.name}: display disconnected` : '');
      }
    }
    async refreshDevices() { try { window.noteSinkLabels((await navigator.mediaDevices.enumerateDevices()).filter(d => d.kind === 'audiooutput')); } catch {} }
    async audioCheck() {
      const wins = [window, ...[...this.outputs.wins.values()].map(o => o.win)].filter(w => !w.closed);
      const lost = this.lostSinks = await window.checkAudioDevices(wins).catch(() => []);
      if (lost.length) console.error('Audio device disconnected:', lost.join(', '));
      this.banner('audio', lost.length ? `Audio device ${lost.join(', ')} disconnected: cues on it are silent or on the default device` : '');
    }
  }

  // Commands that only exist in split mode (the rest go to PbCmd.exec, the same op table the single-process UI uses).
  const EXTRA = {
    'show:replace'(a) { if (this.pbc.exec({ op: 'show:replace', args: a })) { this.hasShow = true; if (this.engine.runs.size) this.pbc.exec({ op: 'rebindRuns' }); } }, // running cues re-attach to the new cue objects
    'show:meta'(a) { if (a.settings) this.show.settings = a.settings; if (a.carts) this.show.carts = a.carts; }, // settings + carts only: cheap, sent on every UI edit
    missing(a) { this.missing = new Set(a.ids || []); },
    // Cart views are UI state (selection): the UI reports them; select() here tells the UI to move its own selection.
    cartViews(a) { this.cartViews = (a.views || []).map(v => ({ cartId: v.cartId, sel: v.sel, select: (i) => { v.sel = i; this.emit('cartSelect', { cartId: v.cartId, idx: i }); } })); },
    mediaInfo(a) { this.media.info = new Map(a.info || []); },
    out(a) { if (OUT.has(a.m)) Promise.resolve(this.outputs[a.m](...(a.a || []))).catch(e => console.error('outputs.' + a.m, e)); },
    preloadLoops(a) { for (const i of a.items || []) LoopBuffers.load(i.file, i.rate).then(() => LoopBuffers.get(i.file, i.rate)); },
    scriptTest(a) { const c = this.engine.find(a.id); if (c && c.type === 'script') this.scriptRun(c); },
    lightTest(a) { const c = this.engine.find(a.id); if (c && c.type === 'light') this.lightSet(c); },
    netTest(a) { const c = this.engine.find(a.id); if (c && c.type === 'network') this.netSend({ protocol: c.netProtocol, host: c.netHost, port: c.netPort, kind: c.netKind, address: c.netAddress, args: c.netArgs, text: c.netText, eol: c.netEol, hex: c.netHex }, c); },
    midiTest(a) { // the inspector's "Send message now"
      const c = this.engine.find(a.id); if (!c || c.type !== 'midi') return;
      const r = MidiOut.encodeCue(c); if (r.error) return this.toast(r.error, 'error');
      if (!c.midiPort) return this.toast('Choose a MIDI port first', 'error');
      this.midiSend(c.midiPort, r.bytes);
    },
    midiCapture(a) { this.midi.capture = !!a.on; },
    vstReady(a) { const w = this.waiters.get(a.req); if (w) { this.waiters.delete(a.req); w(); } },
  };

  window.playback = new Playback();
})();
