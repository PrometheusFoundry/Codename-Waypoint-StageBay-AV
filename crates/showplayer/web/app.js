// StageBay Media Server UI controller: cue list, selection, playhead, files, settings, OSC, hotkeys.
(function () {
  const M = Model;
  const IS_MAC = /Mac/i.test(navigator.platform);
  const $ = (id) => document.getElementById(id);
  const h = (tag, props = {}, ...kids) => {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (v == null) continue;
      if (k === 'class') el.className = v;
      else if (k === 'style') el.setAttribute('style', v);
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else if (k in el && typeof v !== 'string') el[k] = v;
      else el.setAttribute(k, v);
    }
    for (const kid of kids.flat()) if (kid != null) el.append(kid);
    return el;
  };

  function newShow() {
    return {
      app: 'StageBay Media Server', version: 1, name: 'Untitled Show',
      settings: {
        outputs: [{ id: 'main', name: 'Main Output', mode: 'window', displayId: '' }],
        defaultDevice: '', panicTime: 1, goLockout: 0.3, warnAt: 10,
        sampleRate: 48000, autoConvert: true, vstBuffer: 2048, lightPatch: [],
      },
      cues: [],
      carts: [newCart(1)],
    };
  }
  function newCart(n) {
    return { id: 'cart' + Date.now().toString(36) + n, name: `Cart ${n}`, cols: 4, rows: 3, buttons: {} };
  }

  class App {
    static keyName(e) {
      const parts = [];
      if (e.ctrlKey) parts.push('Ctrl');
      if (e.altKey) parts.push('Alt');
      if (e.shiftKey) parts.push('Shift');
      let k = e.key;
      if (/^Key[A-Z]$/.test(e.code)) k = e.code.slice(3);
      else if (/^Digit\d$/.test(e.code)) k = e.code.slice(5);
      else if (/^Numpad/.test(e.code)) k = 'Num' + e.code.slice(6);
      else if (k === ' ') k = 'Space';
      else if (k.length === 1) k = k.toUpperCase();
      parts.push(k);
      return parts.join('+');
    }

    constructor() {
      // Process split (docs/process-split.md): main loads this page with ?sp=split when the playback window exists. Then this window
      // owns the show document and the UI only; the engine, transport and outputs live in the playback window, reached over this.link.
      this.link = new URLSearchParams(location.search).get('sp') === 'split' ? new PbLink(this) : null;
      this.tr = new Transport(this); // GO / playhead / link-next / OSC dispatch (src/transport.js); split: just the playhead / queries, commands go through the port
      this.show = newShow();
      this.file = null;
      this.dirty = false;
      this.selection = new Set();
      this.anchor = null;
      this.missing = new Set();
      this.audioDevices = [];
      this.undoStack = []; this.redoStack = [];
      this.clipboard = null;
      this.rows = new Map();
      this.runsDirty = true;
      this.oscStatus = { running: false };
      this.feedbackCache = {};

      this.engine = this.link ? null : new Engine(this);
      this.pbc = this.link ? null : new PbCmd(this); this.showRev = 0; // every UI -> engine control call goes through this.pb(op, args) (src/pbcmd.js)
      this.snap = this.link ? { runs: [], outputs: { black: false, open: [], patterns: {}, pin: null }, lostSinks: [], playhead: null } : null; this.rs = new Map(); // latest engine.state() and its runs by id: the UI reads these, never live Run objects
      this.outputs = this.link ? new OutputProxy(this) : new OutputManager(this);
      this.vst = new VstHost(this);
      this.inspector = new Inspector(this);
      this.media = new MediaTools(this);
      this.preshow = new PreShow(this);
      this.lightUi = new LightUi(this);
      this.versions = new VersionsUI(this);
      this.preview = new OutputPreview(this);
      this.played = new Set();   // cues that have run since the last Reset (shown greyed out)
      this.cartModes = {};       // per cart: { multiplay, loopAll } — both off by default
      this.listMultiplay = true; // cue list: cues play together unless turned off
      this.editFollowShow = false; // cart edit: selection follows squares clicked on the Show page / pop-out
      this.page = 'edit';   // 'edit' = build the show, 'show' = run it (no editing)
      this.view = 'list';
      this.cartView = new CartView(this, $('cartView'));
      this.cartViews = [this.cartView];
      // Main-window scrub strip: Show page (list or cart) and List view on the Edit page.
      const cartTarget = ScrubPanel.cartTarget(this, this.cartView);
      this.scrub = new ScrubPanel(this, {
        el: $('scrubPanel'),
        visible: () => true, // list and cart, Edit and Show page — on / off from the status bar
        external: (off) => { const b = document.getElementById('sbScrub'); if (b) b.classList.toggle('on', !off); },
        target: () => this.view === 'cart' ? cartTarget() : (this.selectedCues()[0] || (this.page === 'show' ? this.find(this.playhead) : null)),
        onResize: () => this.cartViews.forEach(v => v.layout()),
      });
      this.libFilter = '';

      this.buildToolbar();
      this.bindUi();
      sp.on('output:closed', (frameName) => {
        if (frameName.startsWith('cart:')) this.cartViews = this.cartViews.filter(v => !v.popout);
      });
      this.refreshDevices();
      navigator.mediaDevices.addEventListener('devicechange', () => { this.refreshDevices(); this.audioCheck(); });
      window.onAudioSinkFail = () => this.audioCheck();
      sp.listDisplays().then(d => { this.displayIds = new Set(d.map(x => x.id)); });
      sp.on('menu', (cmd, arg) => this.menu(cmd, arg));
      sp.on('osc:message', (m) => this.handleOsc(m));
      sp.on('pb:health', (h) => this.banner('pbhealth', h.level === 'frozen' ? 'Playback window not answering: outputs may be frozen' : h.level === 'crashed' ? `Playback window restarted (${h.reason}): cues were stopped` : ''));
      sp.on('osc:status', (s) => { this.oscStatus = s; this.renderOscBadge(); if (s.error) this.toast(`OSC port ${s.port} unavailable: ${s.error}`, 'error'); });
      sp.on('app:request-close', () => this.requestClose());
      sp.on('displays:changed', () => this.displaysChanged());
      sp.getPrefs().then(p => { this.prefs = p; this.autosaveCfg = { enabled: true, minutes: 5, ...(p.autosave || {}) }; this.prefsReady = true; this.maybeStartup(); });
      sp.on('autosave:config', (cfg) => {
        this.autosaveCfg = cfg;
        this.autosaveDue = Date.now() + cfg.minutes * 60000;
        this.toast(cfg.enabled ? `Autosave on — every ${cfg.minutes} min` : 'Autosave off');
      });
      setInterval(() => this.autosaveTick(), 5000);

      this.renderAll();
      // A timer, not requestAnimationFrame: rAF stops while the main window is covered, which would
      // freeze the pop-out cart and status displays driven from here.
      setInterval(() => this.frame(), 33);
      setInterval(() => this.slowTick(), 200);
      // Crash recovery: while there are unsaved changes, keep a recovery copy (~every 20 s).
      setInterval(() => this.recoveryTick(), 20000);
      this.thumbs = new Map(); // file -> thumbnail URL ('' while being made, null = none)
      sp.onPackageProgress((p) => this.packageProgress(p));
    }

    // ---------- crash recovery ----------
    async recoveryTick() {
      if (!this.dirty) return;
      // Fold in current plug-in state (bounded to 2 s) so recovery doesn't restore stale VST settings.
      // Skipped while cues run (the host is busy); one collection at a time, reused if a slow one is still going.
      if (this.vst && this.vst.loaded.size && !(this.snap && this.snap.runs.length)) {
        const p = this.vstCollect || (this.vstCollect = this.vst.collectStates().catch(() => {}).finally(() => { this.vstCollect = null; }));
        await Promise.race([p, new Promise(r => setTimeout(r, 2000))]);
      }
      if (!this.dirty) return;
      sp.recoveryPut({ meta: { file: this.file, name: this.show.name, at: Date.now() }, data: this.serialize() });
      this.recoveryWritten = true;
    }
    clearRecovery() { sp.recoveryClear(); this.recoveryWritten = false; }
    loadShowData(data, file, { dirty = false } = {}) {
      this.pb('hardStop');
      this.outputs.closeAll();
      const base = newShow();
      this.show = { ...base, ...data, settings: { ...base.settings, ...(data.settings || {}) } };
      this.show.cues = (data.cues || []).map(M.normalize);
      if (!Array.isArray(data.carts) || !data.carts.length) this.show.carts = base.carts;
      this.syncShow();
      this.file = file; this.dirty = dirty;
      this.selection.clear(); this.undoStack = []; this.redoStack = [];
      const first = M.flatten(this.show.cues)[0];
      this.playhead = first ? first.cue.id : null;
      this.preshowAsked = false;
    }
    async recover(rec) {
      this.loadShowData(rec.data, rec.meta.file && (await sp.filesExist([rec.meta.file]))[0] ? rec.meta.file : null, { dirty: true });
      await this.checkMissing();
      this.renderAll();
      this.vst.loadShow();
      this.played.clear();
      this.media.info.clear();
      this.media.check(this.media.mediaCues(), { auto: false });
      this.preloadLoops(this.media.mediaCues());
      this.toast(`Recovered "${this.show.name}" from ${new Date(rec.meta.at).toLocaleTimeString()} — save it to keep it`, 'ok');
    }

    // ---------- helpers ----------
    find(id) { return M.find(this.show.cues, id); }
    // Split: a command over the port (fire and forget, returns its sequence number); single process: run it here and return its result.
    pb(op, args) { return this.link ? this.link.send(op, args) : this.pbc.exec({ op, args }); }
    syncShow() { this.pb('show:replace', { show: this.show, rev: ++this.showRev }); } // the playback replica follows the UI document
    // Settings + carts are small and change on many edits (cart squares, escMode, outputs...): sent whenever they differ from the last copy.
    syncMeta() {
      if (!this.link) return;
      const sig = JSON.stringify([this.show.settings, this.show.carts]);
      if (sig !== this.metaSig) { this.metaSig = sig; this.pb('show:meta', { settings: this.show.settings, carts: this.show.carts }); }
    }
    // What the playback window needs from UI state: cart selections, missing files, media info (frame rates). Sent when changed.
    syncAux(force) {
      if (!this.link) return;
      const views = this.cartViews.map(v => ({ cartId: v.cartId, sel: v.sel })), vs = JSON.stringify(views);
      if (force || vs !== this.cvSig) { this.cvSig = vs; this.pb('cartViews', { views }); }
      const ms = [...this.missing].join('|');
      if (force || ms !== this.missSig) { this.missSig = ms; this.pb('missing', { ids: [...this.missing] }); }
      const mi = this.media.info;
      if (force || mi.size !== this.miSize) { this.miSize = mi.size; this.pb('mediaInfo', { info: [...mi].map(([f, i]) => [f, { video: i && i.video ? { fps: i.video.fps } : null }]) }); }
    }
    syncModes() { this.pb('modes', { listMultiplay: this.listMultiplay, editLoop: this.editLoop, cartModes: this.cartModes }); }
    // Transport state lives in src/transport.js (split: in the playback window; this.tr holds the mirrored playhead).
    // These keep the existing app.playhead / app.loopAllCues call sites working. A UI-side change is told to playback (split).
    get playhead() { return this.tr.playhead; }
    set playhead(v) { this.tr.playhead = v; if (this.link) this.link.phSeq = this.pb('setPlayhead', { id: v, select: false }) || this.link.phSeq; }

    // ---------- process split: what the playback window tells us ----------
    // Snapshot (~30 Hz): its time stamps are in the playback window's clock, so re-stamp with ours (views interpolate from `at`).
    onState(d) {
      const s = d.snap, t = performance.now() / 1000;
      s.at = t; for (const r of s.runs) r.at = t;
      this.snap = s; this.rs = new Map(s.runs.map(r => [r.id, r])); this.lostSinks = s.lostSinks;
      if (d.changed) this.runsChanged = true;
      if (d.ack >= this.link.phSeq && s.playhead !== this.tr.playhead) { this.tr.playhead = s.playhead; this.playheadDirty = true; } // (not while our own playhead write is in flight)
      const sig = JSON.stringify(s.outputs);
      if (sig !== this.outSig) { this.outSig = sig; this.renderBlack(); } // outputs opened / closed / black / pattern / pin editing
    }
    // Reply to our hello on every (re)link. A UI that reloaded (crash) adopts the running show from the playback replica instead of
    // overwriting it with an empty one; a fresh or restarted playback gets the UI document pushed. Returns true when adopted.
    onHello(m) {
      const fresh = !this.showRev && !this.dirty && !this.file && !M.flatten(this.show.cues).length;
      if (m.hasShow && fresh && (m.show.cues.length || m.runs)) {
        this.startupShown = this.adopted = true; this.show = m.show; this.file = null; this.dirty = true; this.selection.clear(); this.undoStack = []; this.redoStack = [];
        this.tr.playhead = m.playhead; this.metaSig = JSON.stringify([this.show.settings, this.show.carts]);
        this.closeModal(); this.renderAll(); this.updateTitle();
        if (m.modes) { Object.assign(this, { listMultiplay: m.modes.listMultiplay, editLoop: m.modes.editLoop, cartModes: m.modes.cartModes || {} }); this.loopAllCues = new Set(m.loopAll || []); $('listMpBtn').textContent = this.listMultiplay ? 'MULTIPLAY ON' : 'MULTIPLAY OFF'; $('listMpBtn').classList.toggle('on', this.listMultiplay); this.renderEditButtons(); }
        this.checkMissing().then(() => { this.syncAux(true); this.renderList(); });
        this.toast(`Control window restarted: "${this.show.name}" restored from the playback window (unsaved, save it)`, 'ok');
        return true;
      }
      const was = this.snap.outputs.open.slice(); // outputs that were open before a playback restart: reopen them
      this.syncShow(); this.metaSig = null; this.syncMeta(); this.syncModes(); this.syncAux(true); this.updateLoopAllCues();
      for (const id of was) this.outputs.ensure(id);
      return false;
    }
    onPbEvent(d) {
      switch (d.kind) {
        case 'toast': this.toast(d.msg, d.level); break;
        case 'banner': this.banner(d.key, d.msg); break;
        case 'played': this.played.add(d.id); this.runsChanged = true; break;
        case 'cueProps': this.cuePropsChanged(d.id, d.props); break;
        case 'midiPorts': this.midiPorts = d; break;
        case 'lights': this.lightSnap = d; if (this.lightDash) this.lightDash.update(); break;
        case 'tc': this.tcNow = d; break;
        case 'midiCaptured': if (this.onMidiCaptured) this.onMidiCaptured(d); break;
        case 'armed': this.armChanged(d.ids, d.on); break;
        case 'targetChanged': this.targetChanged(d.id, d.nt); break;
        case 'unplayed': this.unplayed(d.ids); break;
        case 'playhead': this.tr.playhead = d.id; this.onPlayhead(d.id, d.select); break;
        case 'cartSelect': this.cartViews.filter(v => v.cartId === d.cartId).forEach(v => v.select(d.idx, { quiet: true })); break;
        case 'resetPlayed': this.resetPlayed(); break;
        case 'oscCartMode': this.oscCartMode(d.cmd, d.arg); break;
        case 'timerFrom': { const c = this.find(d.id); if (c) this.editMany([c], { timerFrom: Math.max(0, (c.timerFrom || 0) + d.secs) }); break; }
        case 'pin': for (const p of d.outs) { const o = this.show.settings.outputs.find(x => x.id === p.id); if (o && JSON.stringify(o.pin) !== JSON.stringify(p.pin)) { o.pin = p.pin; this.markDirty(); } } break;
        case 'warn': { const c = this.find(d.id); if (c) this.media.warnPlayback(c); break; }
        case 'vstEnsure': { const c = this.find(d.id); Promise.resolve(c && this.vst.ensure(c)).catch(() => {}).then(() => this.pb('vstReady', { req: d.req })); break; }
      }
    }
    get loopAllCues() { return this.tr.loopAllCues; } set loopAllCues(v) { this.tr.loopAllCues = v; }
    // Host methods used by the engine, outputs and transport (documented in engine.js / outputs.js / transport.js).
    onPlayhead(id, select) {
      if (select && id) { this.selection = new Set([id]); this.anchor = id; this.uiDirty = true; }
      // Redraws are coalesced into the next frame: a burst of /next commands (OSC flood, a stuck
      // Companion button) can't freeze the UI.
      this.playheadDirty = true;
    }
    onOutputClosed(id) { if (this.engine) this.engine.onOutputClosed(id); }
    // Arm / Disarm and Reset cues ran in the engine (shared cue objects in one process, a replica in split mode).
    cuePropsChanged(id, props) { const c = this.find(id); if (c) Object.assign(c, props); this.markDirty(); this.uiDirty = true; this.runsChanged = true; }
    oscReply(to, address, args) { sp.oscReply(to, address, args); }
    netSend() { this.toast('Network cues need the split playback window (not --sp-single)', 'error'); }
    midiSend() { this.toast('MIDI cues need the split playback window (not --sp-single)', 'error'); }
    armChanged(ids, on) { for (const id of ids) { const c = this.find(id); if (c) c.armed = on; } this.markDirty(); this.uiDirty = true; this.runsChanged = true; }
    targetChanged(id, nt) { const c = this.find(id); if (c) c.target = nt; this.markDirty(); this.uiDirty = true; }
    unplayed(ids) { for (const id of ids) this.played.delete(id); this.runsChanged = true; this.uiDirty = true; }
    oscCartMode(cmd, arg) {
      if (cmd === 'multiplay') {
        if (this.view === 'list') { this.setListMultiplay(arg == null ? !this.listMultiplay : !!Number(arg)); return; }
        const m = this.cartMode(this.cartView.cartId); this.setMultiplay(arg == null ? !m.multiplay : !!Number(arg));
      } else { const m = this.cartMode(this.cartView.cartId); this.setLoopAll(arg == null ? !m.loopAll : !!Number(arg)); }
    }
    selectedCues() { return M.flatten(this.show.cues, true).map(r => r.cue).filter(c => this.selection.has(c.id)); }
    docChanged() { if (this.link) this.syncShow(); this.markDirty(); } // cue fields changed outside editMany: (split) send the whole document again
    markDirty() {
      this.syncMeta(); // (split) cart squares, settings and escMode edits reach the playback replica here
      if (!this.dirty) {
        this.dirty = true; this.updateTitle();
        if (this.autosaveCfg) this.autosaveDue = Date.now() + this.autosaveCfg.minutes * 60000;
      }
    }

    // ---------- autosave (File › Autosave) ----------
    async autosaveTick() {
      const cfg = this.autosaveCfg;
      if (!cfg || !cfg.enabled || !this.dirty || this.autosaving || !this.autosaveDue || Date.now() < this.autosaveDue) return;
      this.autosaving = true;
      try {
        if (this.file) {
          await this.save(false, { quiet: true });
          this.toast(`Autosaved ${this.file.split(/[\\/]/).pop()} at ${new Date().toTimeString().slice(0, 5)}`, 'ok');
        } else {
          await sp.autosave(this.serialize());
          this.autosaveDue = Date.now() + cfg.minutes * 60000;
          if (!this.warnedUnsaved) { this.warnedUnsaved = true; this.toast('Autosave: this show has never been saved — a backup copy is kept, but use File › Save As to give it a file.', 'error'); }
        }
      } catch (e) { this.toast('Autosave failed: ' + e.message, 'error'); }
      this.autosaving = false;
    }

    // ---------- startup: last session / open / new ----------
    // Split: wait for the hello result first, so a reloaded UI that adopts the running show never shows the welcome dialog over it.
    maybeStartup() { if (this.prefsReady && (!this.link || this.link.ready)) this.startupDialog(); }
    async startupDialog() {
      if (this.startupShown) return;
      this.startupShown = true;
      const last = (this.prefs.recent || [])[0];
      const exists = last ? (await sp.filesExist([last]))[0] : false;
      const name = last ? last.split(/[\\/]/).pop().replace(/\.(showplayer|stagebay-media)$/i, '') : '';
      const big = (icon, title, sub, fn, disabled, cls = '') => h('button', { class: 'start-btn ' + cls, disabled, onclick: () => { this.closeModal(); fn(); } },
        h('span', { class: 'start-ico' }, icon), h('span', { class: 'start-txt' }, h('b', {}, title), h('small', {}, sub)));
      // The last session didn't end cleanly (crash, power cut, killed): offer its recovery copy first.
      const rec = await sp.recoveryGet();
      if (this.adopted) return; // the show was adopted while we were reading
      const body = h('div', { class: 'mbody start' },
        rec && rec.data ? big(Icon('lifebuoy', 22), 'Recover unsaved show', `"${rec.meta.name || 'Untitled'}" — changes from ${new Date(rec.meta.at).toLocaleString()} that were never saved (StageBay Media Server didn't close normally)`,
          () => this.recover(rec), false, 'recover') : null,
        big(Icon('history', 22), 'Load last saved session', exists ? `${name} — ${last}` : (last ? `Not found: ${last}` : 'No saved session yet'), () => this.open(last), !exists),
        big(Icon('folder', 22), 'Load a session…', 'Choose a StageBay Media show file', () => this.open()),
        big(Icon('filePlus', 22), 'New session', 'Start with an empty show', () => { if (rec) this.clearRecovery(); }));
      this.openModal('Welcome to StageBay Media Server', body);
    }
    updateTitle() { const t = `StageBay Media Server — ${this.file ? this.file.split(/[\\/]/).pop() : this.show.name}${this.dirty ? ' •' : ''}`; sp.setTitle(t); if (window.TitleBar) TitleBar.setTitle(t); }
    // ---------- undo / redo ----------
    // Two kinds of steps share one stack, in the order they happened:
    //   struct — adding / deleting / moving cues, cart squares: a copy of cues + carts
    //   props  — an inspector edit (knob, field, waveform handle…): just the old values of those fields,
    //            so undoing a level change also changes a cue that is playing.
    // A drag or a run of edits to the same field(s) of the same cue(s) within 1.5 s is one step.
    pushUndo(e) { this.undoStack.push(e); if (this.undoStack.length > 200) this.undoStack.shift(); this.redoStack = []; this.trimUndo(); }
    // Struct steps hold a copy of the whole show: with a very big show, 200 of them could take hundreds of MB.
    // Keep the history under ~64 MB by dropping the oldest struct steps (small field edits are kept).
    trimUndo(limitChars = 32 * 1024 * 1024) {
      const size = (st) => st.reduce((a, e) => a + (e.data ? e.data.length : 0), 0);
      let total = size(this.undoStack) + size(this.redoStack);
      while (total > limitChars) {
        const i = this.undoStack.findIndex(e => e.kind === 'struct');
        if (i < 0 || this.undoStack.filter(e => e.kind === 'struct').length <= 3) break; // always keep the last few
        total -= this.undoStack[i].data.length;
        this.undoStack.splice(i, 1);
      }
    }
    snapshot(label = 'Edit', coalesce = null) {
      const top = this.undoStack[this.undoStack.length - 1], now = Date.now();
      if (coalesce && top && top.kind === 'struct' && top.coalesce === coalesce && now - top.t < 1500) { top.t = now; return; }
      this.pushUndo({ kind: 'struct', label, coalesce, t: now, data: JSON.stringify({ cues: this.show.cues, carts: this.show.carts }) });
    }
    recordProps(cues, props) {
      const keys = Object.keys(props).filter(k => !k.startsWith('_'));
      if (!keys.length || !cues.length) return;
      const now = Date.now(), sig = cues.map(c => c.id).join(',') + '|' + keys.join(',');
      const top = this.undoStack[this.undoStack.length - 1];
      if (top && top.kind === 'props' && top.sig === sig && now - top.t < 1500) { top.t = now; return; }
      const changes = [];
      for (const c of cues) for (const k of keys) if (k in c && JSON.stringify(c[k]) !== JSON.stringify(props[k])) changes.push({ id: c.id, k, v: JSON.stringify(c[k] ?? null) });
      if (!changes.length) return;
      const nice = (k) => ({ volume: 'Volume', trimDb: 'Trim', gainAuto: 'Gain automation', start: 'In point', end: 'Out point', posX: 'Position X', posY: 'Position Y',
        scaleX: 'Scale', fadeIn: 'Fade in', fadeOut: 'Fade out', loops: 'Play count' })[k] || k.replace(/([A-Z])/g, ' $1').replace(/^./, s => s.toUpperCase());
      const who = cues.length === 1 ? `cue ${cues[0].number || cues[0].name}` : `${cues.length} cues`;
      this.pushUndo({ kind: 'props', sig, t: now, label: `${keys.slice(0, 2).map(nice).join(', ')}${keys.length > 2 ? '…' : ''} on ${who}`, changes });
    }
    // The opposite step, made from the current state (pushed to the other stack).
    inverseOf(e) {
      if (e.kind === 'struct') return { kind: 'struct', label: e.label, t: 0, data: JSON.stringify({ cues: this.show.cues, carts: this.show.carts }) };
      return { kind: 'props', label: e.label, t: 0, changes: e.changes.map(ch => { const c = this.find(ch.id); return { ...ch, v: JSON.stringify(c ? c[ch.k] ?? null : null) }; }) };
    }
    applyStep(e) {
      if (e.kind === 'struct') {
        const d = JSON.parse(e.data);
        const restored = Array.isArray(d) ? d : d.cues; // (pre-V7 steps were cue arrays)
        // Undo never takes a cue out of the list or a cart: anything that exists now but not in the
        // restored state is put back where it is now (same parent, after the same neighbour).
        const has = new Set(); M.walk(restored, c => { has.add(c.id); });
        const keep = (list, parent) => list.forEach((c, i) => {
          if (!has.has(c.id)) {
            // (a group made after the snapshot keeps only children that aren't back in their old place)
            const prune = (n) => { if (n.children) { n.children = n.children.filter(ch => !has.has(ch.id)); n.children.forEach(prune); } };
            prune(c);
            const target = parent && has.has(parent.id) ? M.find(restored, parent.id).children : restored;
            const prev = list.slice(0, i).reverse().find(x => target.some(y => y.id === x.id));
            target.splice(prev ? target.findIndex(y => y.id === prev.id) + 1 : (parent ? target.length : 0), 0, c);
            M.walk([c], x => { has.add(x.id); });
          } else if (c.children) keep(c.children, c);
        });
        keep(this.show.cues, null);
        if (!Array.isArray(d) && d.carts) {
          const now = this.show.carts;
          for (const cur of now) {
            let rc = d.carts.find(x => x.id === cur.id);
            if (!rc) { d.carts.push(cur); continue; }
            const placed = new Set(Object.values(rc.buttons).map(b => b.cueId));
            for (const [idx, b] of Object.entries(cur.buttons)) {
              if (placed.has(b.cueId) || !this.find(b.cueId) && !has.has(b.cueId)) continue;
              let at = rc.buttons[idx] ? -1 : +idx;
              if (at < 0) for (let k = 0; k < rc.cols * rc.rows; k++) if (!rc.buttons[k]) { at = k; break; }
              if (at >= 0) { rc.buttons[at] = b; placed.add(b.cueId); }
            }
          }
          this.show.carts = d.carts;
        }
        this.show.cues = restored;
        // Cues that are playing keep running, now attached to the restored cue objects.
        this.syncShow(); this.pb('rebindRuns');
        this.afterStructure();
        return;
      }
      const touched = new Set(), changes = [];
      for (const ch of e.changes) {
        const c = this.find(ch.id); if (!c) continue;
        c[ch.k] = JSON.parse(ch.v);
        touched.add(c); changes.push({ id: c.id, props: { [ch.k]: c[ch.k] } });
      }
      this.pb('show:patch', { changes });
      for (const c of touched) this.renderRow(c);
      this.markDirty(); this.inspector.render(); this.renderStandby(); this.refreshCarts();
    }
    undo() {
      const e = this.undoStack.pop();
      if (!e) { this.toast('Nothing to undo'); return; }
      this.redoStack.push(this.inverseOf(e));
      this.applyStep(e);
      this.toast(`Undo: ${e.label}`);
    }
    redo() {
      const e = this.redoStack.pop();
      if (!e) { this.toast('Nothing to redo'); return; }
      this.undoStack.push(this.inverseOf(e));
      this.applyStep(e);
      this.toast(`Redo: ${e.label}`);
    }
    afterStructure() {
      this.syncShow();
      for (const id of [...this.selection]) if (!this.find(id)) this.selection.delete(id);
      if (this.playhead && !this.find(this.playhead)) this.playhead = null;
      this.markDirty(); this.renderList(); this.inspector.render(); this.renderStandby(); this.refreshCarts();
    }

    // ---------- played state ----------
    markPlayed(cue) {
      if (this.played.has(cue.id)) return;
      this.played.add(cue.id);
      this.runsChanged = true; // (it is playing: its row is redrawn with the others that are playing)
    }
    resetPlayed() {
      this.played.clear();
      this.runsDirty = true;
      this.cartViews.forEach(v => { v.cells.forEach(c => { c.cls = null; }); });
      this.toast('Cues reset');
    }

    // ---------- EDIT LOOP / EDIT FOLLOWS SHOW (list and cart, Edit page) ----------
    // EDIT LOOP: GO / play / stop / end never move the selection or standby to the next cue, so the cue
    // being adjusted can be played again and again.
    setEditLoop(on) {
      this.editLoop = on; this.syncModes();
      this.renderEditButtons();
      this.toast(on ? 'EDIT LOOP on — playing a cue keeps it selected' : 'EDIT LOOP off — the next cue becomes the standby after each one');
    }
    setEditFollow(on) { this.editFollowShow = on; this.renderEditButtons(); }
    renderEditButtons() {
      const ef = $('listEfBtn'), el = $('listElBtn');
      if (ef) { ef.textContent = this.editFollowShow ? 'EDIT FOLLOWS SHOW: ON' : 'EDIT FOLLOWS SHOW: OFF'; ef.classList.toggle('on', this.editFollowShow); }
      if (el) { el.textContent = this.editLoop ? 'EDIT LOOP: ON' : 'EDIT LOOP: OFF'; el.classList.toggle('on', !!this.editLoop); }
      this.cartViews.forEach(v => v.renderMultiplay());
    }

    // ---------- list MULTIPLAY ----------
    // ON (default, as before): cues started from the list play together. OFF: GO / double-click stops the
    // other cues that were started from the list (not cart cues, not children of what's starting).
    setListMultiplay(on) {
      this.listMultiplay = on; this.syncModes();
      const b = $('listMpBtn'); b.textContent = on ? 'MULTIPLAY ON' : 'MULTIPLAY OFF'; b.classList.toggle('on', on);
      this.toast(on ? 'List MULTIPLAY on — cues play together' : 'List MULTIPLAY off — GO stops the other list cues');
    }
    listSolo(cue) { return this.tr.listSolo(cue); }

    // ---------- cart transport ----------
    // MULTIPLAY and LOOP ALL are per cart (runtime, off by default for every cart).
    cartMode(cartId) {
      this.cartModes = this.cartModes || {};
      return this.cartModes[cartId] || (this.cartModes[cartId] = { multiplay: false, loopAll: false });
    }
    cartCueIds(cart) { return new Set(Object.values(cart.buttons).map(b => b.cueId).filter(id => this.find(id))); }
    // Cues looped by LOOP ALL = cues on carts whose LOOP ALL is on.
    updateLoopAllCues() {
      const ids = new Set();
      for (const cart of this.show.carts) if (this.cartMode(cart.id).loopAll) this.cartCueIds(cart).forEach(id => ids.add(id));
      this.loopAllCues = ids;
      // Decode those audio cues now, so their loops are gapless (sample-accurate buffer playback).
      this.preloadLoops([...ids].map(id => this.find(id)).filter(c => c && c.type === 'audio'), true);
      this.pb('loopAll', { ids: [...ids] });
    }
    setMultiplay(on, cartId = this.cartView.cartId) {
      this.cartMode(cartId).multiplay = on; this.syncModes();
      this.cartViews.forEach(v => v.renderMultiplay());
    }
    setLoopAll(on, cartId = this.cartView.cartId) {
      this.cartMode(cartId).loopAll = on; this.syncModes();
      this.updateLoopAllCues();
      this.cartViews.forEach(v => v.renderMultiplay());
      const cart = this.show.carts.find(c => c.id === cartId);
      this.toast(on ? `LOOP ALL on for ${cart ? cart.name : 'this cart'} — its audio/video cues loop` : `LOOP ALL off for ${cart ? cart.name : 'this cart'} — cues use their own play count`);
    }
    // Trigger a cart square by its click behaviour. With this cart's MULTIPLAY off, starting a square
    // stops the other cues of the same cart.
    cartTrigger(b, cue, cv, idx, handover = null) { this.pbc.cartTrigger(b, cue, cv ? cv.cart : this.cartView.cart, idx, handover); } // host seam (Transport.linkNext): playback-internal, the handover holds a Run
    cartFire(b, cue, cv, idx) { const cart = cv ? cv.cart : this.cartView.cart; this.pb('cartTrigger', { cueId: cue.id, cartId: cart ? cart.id : null, idx, mode: b && b.mode }); }

    handOff(r, handover) { return this.tr.handOff(r, handover); }
    linkNext(run, ho = null, wrap = true) { return this.tr.linkNext(run, ho, wrap); }
    cueFinished(run) { this.tr.cueFinished(run); }

    // ---------- pages (Edit / Show) ----------
    setPage(page, { skipCheck = false } = {}) {
      if (page === this.page) return;
      // Going to the Show page: offer the pre-show check (never required — Enter goes straight on).
      if (page === 'show' && !skipCheck && !this.preshowAsked && this.show.settings.preshowPrompt !== false && M.flatten(this.show.cues).length) {
        this.preshowAsked = true;
        this.preshow.offer(() => this.setPage('show', { skipCheck: true }));
        return;
      }
      if (page === 'show') this.savedEditSel = { sel: [...this.selection], anchor: this.anchor };
      else if (page === 'edit' && this.view === 'list' && this.savedEditSel && !this.editFollowShow) {
        // EDIT FOLLOWS SHOW off: come back to the cue you were editing, not the one the show moved to.
        const keep = this.savedEditSel.sel.filter(id => this.find(id));
        if (keep.length) { this.selection = new Set(keep); this.anchor = this.savedEditSel.anchor; }
      }
      this.page = page;
      document.body.classList.toggle('page-show', page === 'show');
      document.body.classList.toggle('page-edit', page === 'edit');
      $('pageEdit').classList.toggle('active', page === 'edit');
      $('pageShow').classList.toggle('active', page === 'show');
      if (page === 'show' && this.cartView && !this.editFollowShow) { this.cartView.sel = null; this.cartView.multi = null; }
      this.renderList();
      this.refreshCarts(true);
      this.inspector.render();
      this.renderSideNav();
      setTimeout(() => this.cartViews.forEach(v => v.layout()), 0);
    }

    // ---------- views (cue list / carts) ----------
    setView(view, cartId) {
      this.view = view;
      if (view === 'cart' && cartId) { this.cartView.cartId = cartId; this.cartView.sel = null; this.cartView.build(); }
      $('listWrap').classList.toggle('hidden', view !== 'list');
      $('cartView').classList.toggle('hidden', view !== 'cart');
      $('toolbar').classList.toggle('cartmode', view === 'cart');
      document.body.classList.toggle('view-list', view === 'list');
      if (view === 'cart') this.cartView.layout();
      this.renderSideNav();
    }
    // Cue library (cart sidebar): Ctrl-click toggles, Shift-click selects a range — multi-cue editing.
    libClick(cue, e) {
      if (e.shiftKey && this.anchor) {
        const flat = M.flatten(this.show.cues, true).map(r => r.cue.id);
        const [a, b] = [flat.indexOf(this.anchor), flat.indexOf(cue.id)].sort((x, y) => x - y);
        this.selection = new Set(flat.slice(a, b + 1));
      } else if (e.ctrlKey || e.metaKey) {
        this.selection.has(cue.id) ? this.selection.delete(cue.id) : this.selection.add(cue.id);
        this.anchor = cue.id;
      } else { this.selection = new Set([cue.id]); this.anchor = cue.id; }
      if (this.inspector.tab === 'square' || this.inspector.tab === 'cartgrid') this.inspector.tab = 'basics';
      this.renderListClasses(); this.inspector.render(); this.renderLibSel();
    }
    selectCue(id) {
      this.selection = new Set([id]); this.anchor = id;
      this.renderListClasses(); this.inspector.render(); this.renderLibSel();
    }
    addCart() {
      const c = newCart(this.show.carts.length + 1);
      this.show.carts.push(c);
      this.markDirty(); this.renderSideNav();
      return c;
    }
    async deleteCart(id, { confirmed = false } = {}) {
      const cart = this.show.carts.find(c => c.id === id);
      if (!cart) return;
      const r = confirmed ? 0 : await sp.confirm({ message: `Delete "${cart.name}"?`, detail: 'Only the cart page is removed; its cues stay in the cue list.', buttons: ['Delete', 'Cancel'] });
      if (r !== 0) return;
      this.show.carts = this.show.carts.filter(c => c !== cart);
      if (!this.show.carts.length) this.show.carts.push(newCart(1)); // always keep one (empty) cart
      delete this.cartModes[id];
      this.updateLoopAllCues();
      this.markDirty();
      this.cartViews.forEach(v => { if (v.cartId === id) v.cartId = this.show.carts[0].id; v.sel = null; });
      this.refreshCarts(true);
      this.renderSideNav();
    }
    // Right-click on a cart (sidebar or cart tab): Rename / Delete. el = the clicked element (inline rename).
    cartMenu(cartId, e, el) {
      const doc = el.ownerDocument;
      doc.querySelectorAll('.ctx-menu').forEach(m => m.remove());
      const cart = this.show.carts.find(c => c.id === cartId);
      if (!cart) return;
      const menu = doc.createElement('div');
      menu.className = 'ctx-menu';
      const add = (label, fn, cls = '') => { const b = doc.createElement('button'); b.append(label); b.className = cls; b.addEventListener('click', () => { menu.remove(); fn(); }); menu.append(b); };
      const head = doc.createElement('div'); head.className = 'ctx-head'; head.textContent = cart.name; menu.append(head);
      add(Icon.label('pencil', 'Rename…'), () => this.renameCartInline(cartId, el));
      add(Icon.label('trash', 'Delete cart'), () => this.deleteCart(cartId), 'danger');
      menu.style.left = `${e.clientX}px`; menu.style.top = `${e.clientY}px`;
      doc.body.append(menu);
      const r = menu.getBoundingClientRect(), W = doc.defaultView.innerWidth, H = doc.defaultView.innerHeight;
      if (r.right > W) menu.style.left = `${W - r.width - 4}px`;
      if (r.bottom > H) menu.style.top = `${H - r.height - 4}px`;
      const close = (ev) => { if (!menu.contains(ev.target)) { menu.remove(); doc.removeEventListener('pointerdown', close, true); } };
      setTimeout(() => doc.addEventListener('pointerdown', close, true), 0);
    }
    // Right-click on a cue row (Edit page): Delete (groups too), Ungroup, Duplicate, Copy, Paste.
    listMenu(cue, e) {
      if (this.page !== 'edit') return;
      if (!this.selection.has(cue.id)) { this.selection = new Set([cue.id]); this.anchor = cue.id; this.renderListClasses(); this.inspector.render(); }
      document.querySelectorAll('.ctx-menu').forEach(m => m.remove());
      const sel = this.topLevelSelection();
      const menu = h('div', { class: 'ctx-menu' });
      const add = (label, fn, cls = '') => menu.append(h('button', { class: cls, onclick: () => { menu.remove(); fn(); } }, label));
      menu.append(h('div', { class: 'ctx-head' }, sel.length > 1 ? `${sel.length} cues` : `${cue.number ? cue.number + ' · ' : ''}${cue.name}`));
      add(Icon.label('copy', 'Copy'), () => this.copy());
      if (this.clipboard) add(Icon.label('paste', 'Paste after'), () => this.paste());
      if (this.copiedProps) add(Icon.label('paste', 'Paste properties (colour, notes, waits, armed)'), () => { this.editMany(this.selectedCues(), { ...this.copiedProps }); this.toast('Pasted cue properties'); });
      add(Icon.label('copy', 'Duplicate'), () => this.duplicate());
      if (sel.length > 1) add(Icon.label('stack', 'Group'), () => this.groupSelected());
      if (sel.some(c => c.type === 'group')) add(Icon.label('folder', 'Ungroup (keep the cues)'), () => this.ungroup());
      const n = sel.reduce((a, c) => a + 1 + M.descendants(c).length, 0);
      add(Icon.label('trash', sel.some(c => c.type === 'group') ? `Delete group${sel.length > 1 ? 's' : ''} and ${n - sel.length} cue(s) inside` : `Delete${sel.length > 1 ? ` ${sel.length} cues` : ''}`), () => this.deleteSelected(), 'danger');
      menu.style.left = `${e.clientX}px`; menu.style.top = `${e.clientY}px`;
      document.body.append(menu);
      const r = menu.getBoundingClientRect();
      if (r.right > innerWidth) menu.style.left = `${innerWidth - r.width - 4}px`;
      if (r.bottom > innerHeight) menu.style.top = `${innerHeight - r.height - 4}px`;
      const close = (ev) => { if (!menu.contains(ev.target)) { menu.remove(); document.removeEventListener('pointerdown', close, true); } };
      setTimeout(() => document.addEventListener('pointerdown', close, true), 0);
    }
    renameCartInline(cartId, el) {
      const cart = this.show.carts.find(c => c.id === cartId);
      if (!cart || !el) return;
      const doc = el.ownerDocument, input = doc.createElement('input');
      input.type = 'text'; input.value = cart.name; input.className = 'inline-rename';
      const lbl = el.querySelector('.lbl') || el;
      const old = lbl.textContent;
      lbl.textContent = ''; lbl.append(input); input.focus(); input.select();
      let done = false;
      const finish = (commit) => {
        if (done) return; done = true;
        const v = input.value.trim();
        if (commit && v) { cart.name = v; this.markDirty(); } else lbl.textContent = old;
        this.refreshCarts(true);
      };
      input.addEventListener('keydown', (ev) => { ev.stopPropagation(); if (ev.key === 'Enter') finish(true); if (ev.key === 'Escape') finish(false); });
      input.addEventListener('click', (ev) => ev.stopPropagation());
      input.addEventListener('pointerdown', (ev) => ev.stopPropagation());
      input.addEventListener('blur', () => finish(true));
    }
    // Re-render cart squares (labels, layout) in every cart view, main and pop-out.
    refreshCarts(rebuild = false) {
      if (this.cartModes) this.updateLoopAllCues(); // squares changed → which cues LOOP ALL covers
      for (const v of this.cartViews) {
        if (rebuild || !v.cart || v.cart.id !== v.cartId) v.build();
        else { v.renderGrid(); v.renderEditor(); }
      }
      this.renderSideNav();
    }
    popOutCart(cartId) {
      let pv = this.cartViews.find(v => v.popout);
      if (pv && !pv.doc.defaultView.closed) { pv.cartId = cartId; pv.build(); pv.doc.defaultView.focus(); return; }
      const win = window.open('', 'cart:pop', 'popup,width=1100,height=760');
      if (!win) return;
      // Child documents are same-origin about:blank pages; copy our stylesheet rules into them.
      const css = [...document.styleSheets].map(s => { try { return [...s.cssRules].map(r => r.cssText).join('\n'); } catch { return ''; } }).join('\n');
      win.document.open();
      win.document.write(`<!doctype html><html><head><meta charset="utf-8"><base href="${location.href}"><title>StageBay Media Server – Cart</title><style>${css}</style></head><body class="popout"><div id="popRoot"></div></body></html>`);
      win.document.close();
      win.addEventListener('keydown', (e) => this.onKeyDown(e, pv));
      pv = new CartView(this, win.document.getElementById('popRoot'), { popout: true });
      pv.cartId = cartId; pv.build();
      this.cartViews.push(pv);
    }

    // Selection changed: just move the highlight in the cart's cue library (no rebuild, nothing else redrawn).
    renderLibSel() {
      if (!this.libEl || !this.libEl.isConnected) return;
      for (const it of this.libEl.children) it.classList.toggle('sel', this.selection.has(it.dataset.id));
    }
    renderSideNav(libraryOnly = false) {
      const nav = $('sideNav');
      // (library refresh asked for, but there is no library on this page: nothing to do)
      if (libraryOnly && !this.libEl && !(this.view === 'cart' && this.page === 'edit')) return;
      if (!libraryOnly || !this.libEl) {
        nav.innerHTML = '';
        const item = (icon, label, active, onclick, count) => h('div', { class: 'nav-item' + (active ? ' active' : ''), onclick },
          h('span', { class: 'ico' }, icon), h('span', { class: 'lbl' }, label), count != null ? h('span', { class: 'cnt' }, String(count)) : null);
        let n = 0; M.walk(this.show.cues, () => { n++; });
        nav.append(h('div', { class: 'nav-sec' }, 'Cue Lists'),
          item(Icon('list', 15), 'Main Cue List', this.view === 'list', () => this.setView('list'), n),
          h('div', { class: 'nav-sec' }, 'Carts'),
          ...this.show.carts.map(c => {
            const it = item(Icon('grid', 15), c.name, this.view === 'cart' && this.cartView.cartId === c.id, () => this.setView('cart', c.id),
              Object.values(c.buttons).filter(b => this.find(b.cueId)).length);
            it.title = 'Right-click to rename or delete';
            it.addEventListener('contextmenu', (e) => { e.preventDefault(); this.cartMenu(c.id, e, it); });
            return it;
          }),
          item(Icon('plus', 15), 'New cart', false, () => { const c = this.addCart(); this.setView('cart', c.id); }));
        this.libEl = null;
        if (this.view === 'cart' && this.page === 'edit') {
          const search = h('input', { type: 'text', placeholder: 'Filter cues…', value: this.libFilter, oninput: () => { this.libFilter = search.value; this.renderSideNav(true); } });
          this.libEl = h('div', { class: 'lib' });
          nav.append(h('div', { class: 'nav-sec' }, 'Cues — drag onto squares'), h('div', { class: 'lib-search' }, search), this.libEl);
        }
      }
      if (this.libEl) {
        this.libEl.innerHTML = '';
        const f = this.libFilter.toLowerCase();
        for (const { cue, depth } of M.flatten(this.show.cues, true)) {
          if (f && !`${cue.number} ${cue.name}`.toLowerCase().includes(f)) continue;
          const it = h('div', { class: 'lib-item' + (this.selection.has(cue.id) ? ' sel' : ''), draggable: 'true', style: `padding-left:${8 + depth * 12}px`,
            'data-id': cue.id, onclick: (e) => this.libClick(cue, e) },
            h('span', { class: 'ico' }, Icon(M.TYPES[cue.type].icon, 14)), h('span', { class: 'num' }, cue.number), h('span', { class: 'lbl' }, cue.name));
          it.addEventListener('dragstart', (e) => {
            const ids = this.selection.has(cue.id) ? this.selectedCues().map(c => c.id) : [cue.id];
            e.dataTransfer.setData('application/x-showplayer-cues', JSON.stringify(ids));
            e.dataTransfer.effectAllowed = 'copy';
          });
          this.libEl.append(it);
        }
      }
    }

    renderStatus() {
      const runs = this.snap ? this.snap.runs : [];
      let n = 0; M.walk(this.show.cues, () => { n++; });
      const view = this.view === 'list' ? 'Main Cue List' : (this.cartView.cart ? this.cartView.cart.name : 'Cart');
      const t = `${view}  ·  ${n} cue${n === 1 ? '' : 's'}  ·  ${runs.length} active${this.selection.size > 1 ? `  ·  ${this.selection.size} selected` : ''}`;
      if ($('sbLeft').textContent !== t) $('sbLeft').textContent = t;
    }
    nextAfter(cue) { return this.tr.nextAfter(cue); }

    // Persistent warning (stays until cleared or dismissed). One per key; banner(key) with no msg clears it.
    banner(key, msg) {
      this.banners = this.banners || new Map();
      const old = this.banners.get(key);
      if (old) { if (old.msg === msg) return; old.el.remove(); this.banners.delete(key); }
      if (!msg) return;
      sp.log('ERROR', msg);
      const el = h('div', { class: 'toast error banner' }, h('span', {}, msg), h('button', { class: 'x', title: 'Dismiss', onclick: () => { el.remove(); this.banners.delete(key); } }, '×'));
      let box = $('banners'); if (!box) { box = h('div', { id: 'banners' }); document.body.append(box); }
      box.append(el); this.banners.set(key, { el, msg });
    }
    async displaysChanged() {
      if (this.link) return; // split: the playback window owns the outputs and handles this
      this.toast('Display configuration changed');
      const now = new Set((await sp.listDisplays()).map(d => d.id)), was = this.displayIds;
      this.displayIds = now;
      const keep = !!(this.snap && this.snap.runs.length);
      for (const o of this.show.settings.outputs) {
        const gone = !!o.displayId && !now.has(o.displayId);
        if (was && (!o.displayId || (was.has(o.displayId) && now.has(o.displayId)))) continue; // unchanged: don't blink it
        const r = await this.outputs.place(o.id, keep);
        this.banner('disp:' + o.id, r === 'missing' || (gone && keep) ? `Output ${o.name}: display disconnected` : '');
      }
    }
    async audioCheck() {
      if (this.link) return; // split: the playback window checks its own sinks (snapshot.lostSinks)
      const wins = [window, ...[...this.outputs.wins.values()].map(o => o.win)].filter(w => !w.closed);
      const lost = this.lostSinks = await window.checkAudioDevices(wins).catch(() => []);
      if (lost.length) console.error('Audio device disconnected:', lost.join(', '));
      this.banner('audio', lost.length ? `Audio device ${lost.join(', ')} disconnected: cues on it are silent or on the default device` : '');
    }

    toast(msg, kind = '') {
      if (kind === 'error') sp.log('ERROR', msg); // problems shown to the operator also go to the log (Help › Logs)
      const t = h('div', { class: 'toast ' + kind }, msg);
      $('toasts').append(t);
      setTimeout(() => t.remove(), kind === 'error' ? 7000 : 3500);
    }

    // ---------- transport ----------
    goLocked() { return this.tr.goLocked(); }
    go() { this.pb('go'); }
    setPlayhead(id, select = true) { this.pb('setPlayhead', { id, select }); }
    movePlayhead(dir) { this.pb('movePlayhead', { dir }); }
    fireByNumber(num, action = 'start', extra = null) { this.pb('fireByNumber', { num, action, extra }); }
    findByNumber(num) { return this.tr.findByNumber(num); }

    // ---------- editing ----------
    // Decode looping audio cues ahead of time so they start gapless on the first GO.
    preloadLoops(cues, force = false) {
      const rate = this.show.settings.sampleRate, hit = cues.filter(c => c.type === 'audio' && c.file && (force || c.loops !== 1 || (Array.isArray(c.slices) && c.slices.length)));
      if (this.link) { if (hit.length) this.pb('preloadLoops', { items: hit.map(c => ({ file: c.file, rate })) }); return; } // the engine that plays them decodes them
      for (const c of hit) LoopBuffers.load(c.file, rate).then(() => LoopBuffers.get(c.file, rate));
    }
    editMany(cues, props, { noUndo = false } = {}) {
      // Crossfade and Fade to black to next cue are either / or.
      if (props.xfadeNext === true) props = { ...props, ftbNext: false };
      if (props.ftbNext === true) props = { ...props, xfadeNext: false };
      if (!noUndo) this.recordProps(cues, props);
      if ('loops' in props || 'file' in props || 'slices' in props) setTimeout(() => this.preloadLoops(cues), 0);
      const changes = [];
      for (const c of cues) {
        const mine = {};
        for (const [k, v] of Object.entries(props)) if (k in c) { c[k] = v; mine[k] = v; }
        changes.push({ id: c.id, props: mine });
        this.renderRow(c);
      }
      this.pb('show:patch', { changes });
      if ('number' in props || 'name' in props) this.renderStandby();
      if (['number', 'name', 'hotkey', 'color', 'type', 'linkNext'].some(k => k in props)) { this.refreshCarts(); if (this.view === 'cart') this.renderSideNav(true); }
      this.markDirty();
    }
    insertCues(newCues, { after = null, into = null, append = false } = {}) {
      if (!newCues.length) return;
      // Adding cues is not an undo step: Ctrl+Z never removes a cue.
      let list = this.show.cues, idx = list.length;
      const ref = append ? null : after || (this.selection.size ? this.selectedCues().slice(-1)[0] : null);
      if (into) { list = into.children; idx = list.length; }
      else if (ref) { list = M.siblings(this.show.cues, ref.id); idx = list.indexOf(ref) + 1; }
      list.splice(idx, 0, ...newCues);
      this.selection = new Set(newCues.map(c => c.id));
      this.anchor = newCues[0].id;
      if (!this.playhead) this.playhead = M.flatten(this.show.cues)[0].cue.id;
      this.afterStructure();
      this.scrollToRow(newCues[0].id);
    }
    addCue(type) {
      const cue = M.createCue(type, { number: M.nextNumber(this.show.cues) });
      const sel = this.selectedCues();
      if (M.TYPES[type].target && sel.length === 1) {
        const t = sel[0];
        cue.target = t.id;
        cue.name = `${M.TYPES[type].label} ${t.number ? t.number + ' · ' : ''}${t.name}`;
      }
      if (type === 'text') cue.name = 'Text';
      if (type === 'timer') cue.name = 'Timer';
      this.insertCues([cue]);
    }
    async addFiles(paths, opts = {}) {
      const cues = [];
      const bad = [];
      let n = parseFloat(M.nextNumber(this.show.cues));
      for (const p of paths) {
        const type = M.typeForFile(p);
        if (!type) { bad.push(p); continue; }
        const cue = M.createCue(type, { file: p, name: M.baseName(p), number: String(n++) });
        if (type === 'video' && this.show.settings.outputs[0]) cue.output = this.show.settings.outputs[0].id;
        cues.push(cue);
      }
      if (bad.length) this.toast(`Skipped ${bad.length} unsupported file(s): ${bad.map(M.baseName).join(', ')}`, 'error');
      this.insertCues(cues, opts);
      for (const c of cues) if (c.type !== 'image' && c.type !== 'midifile') this.probe(c);
      if (this.view === 'cart') this.renderSideNav(true);
      this.media.check(cues, { auto: true });
      return cues;
    }
    probe(cue) {
      return new Promise((resolve) => {
        const el = document.createElement(cue.type === 'audio' ? 'audio' : 'video');
        el.preload = 'metadata';
        const done = (ok) => {
          clearTimeout(timer);
          if (ok && isFinite(el.duration)) { cue.duration = el.duration; this.renderRow(cue); if (this.selection.has(cue.id)) this.inspector.render(); }
          el.removeAttribute('src'); el.load();
          resolve();
        };
        const timer = setTimeout(() => done(true), 8000);
        el.onloadedmetadata = () => done(true);
        el.onerror = () => done(false);
        el.src = M.fileUrl(cue.file);
      });
    }
    async replaceFile(cues, file) {
      const wasMissing = cues.some(c => this.missing.has(c.id));
      this.recordProps(cues.filter(c => 'file' in c), { file });
      for (const c of cues) { if ('file' in c) { c.file = file; c.alpha = ''; this.missing.delete(c.id); if (c.type !== 'image') this.probe(c); this.renderRow(c); } }
      if (this.link) this.pb('show:patch', { changes: cues.filter(c => 'file' in c).map(c => ({ id: c.id, props: { file, alpha: '' } })) }); // (one process: shared objects)
      this.markDirty();
      this.media.check(cues, { auto: true });
      // Relinked one missing file by hand: look for the other missing ones in the same folder.
      if (wasMissing && this.missing.size) this.relinkFrom(file.replace(/[\\/][^\\/]*$/, ''), { quiet: true });
    }

    // ---------- batch relink ----------
    async relinkMissing() {
      if (!this.missing.size) { this.toast('No missing media — every file is where the show expects it.', 'ok'); return; }
      const folder = await sp.pickFolder();
      if (folder) await this.relinkFrom(folder);
    }
    async relinkFrom(folder, { quiet = false } = {}) {
      const cues = []; M.walk(this.show.cues, c => { if (c.file && this.missing.has(c.id)) cues.push(c); });
      if (!cues.length) return;
      const nameOf = (p) => p.split(/[\\/]/).pop();
      if (!quiet) this.toast(`Searching ${folder} for ${cues.length} missing file(s)…`);
      const r = await sp.mediaFind({ folder, names: [...new Set(cues.map(c => nameOf(c.file)))] });
      const fixed = [];
      for (const c of cues) {
        const n = nameOf(c.file);
        const hit = r.found[n] || (!quiet && r.byBase[n]); // same name; or (asked) same name with another extension
        if (!hit) continue;
        fixed.push([c, hit]);
      }
      if (fixed.length) {
        this.snapshot(`Relink ${fixed.length} file(s)`);
        for (const [c, p] of fixed) { c.file = p; this.missing.delete(c.id); this.renderRow(c); }
        if (this.link) this.pb('show:patch', { changes: fixed.map(([c, p]) => ({ id: c.id, props: { file: p } })) });
        this.markDirty(); this.runsDirty = true; this.inspector.render(); this.refreshCarts();
        this.media.check(fixed.map(x => x[0]), { auto: true });
      }
      const left = this.missing.size;
      if (fixed.length || !quiet) this.toast(`Relinked ${fixed.length} of ${cues.length} missing file(s)${left ? ` — ${left} still missing` : ''}.`, fixed.length ? 'ok' : 'error');
    }

    // ---------- collect & package ----------
    async packageShow() {
      if (this.missing.size && (await sp.confirm({ message: `${this.missing.size} media file(s) are missing`, detail: 'They can\'t be copied into the package. Package anyway?', buttons: ['Package anyway', 'Cancel'] })) !== 0) return;
      await this.vst.collectStates();
      const r = await sp.packageShow({ data: this.serialize(), name: this.show.name || 'Show' });
      if (!r) return;
      const mb = (r.bytes / 1048576).toFixed(r.bytes > 1e9 ? 0 : 1);
      this.toast(`Packaged ${r.count} file(s), ${mb} MB → ${r.file}${r.missing.length ? ` (${r.missing.length} missing, not copied)` : ''}. Open that StageBay Media show on any computer.`, 'ok');
    }
    packageProgress(p) {
      let t = this.pkgToast;
      if (p.finished) { if (t) t.remove(); this.pkgToast = null; return; }
      if (!t || !t.isConnected) { t = this.pkgToast = h('div', { class: 'toast' }); $('toasts').append(t); }
      t.textContent = `Packaging ${p.index}/${p.count}: ${p.file} — ${Math.round(p.total ? p.done / p.total * 100 : 0)}%`;
    }
    // In a cart on the Edit page, copy / paste / delete work on squares.
    cartEdit() { return this.view === 'cart' && this.page === 'edit' ? this.cartView : null; }
    deleteSelected() {
      if (this.cartEdit()) { this.cartEdit().clearSelected(); return; }
      const sel = this.topLevelSelection();
      if (!sel.length) return;
      this.snapshot(sel.length > 1 ? `Delete ${sel.length} cues` : `Delete cue ${sel[0].name}`);
      const flat = M.flatten(this.show.cues);
      const lastIdx = Math.max(...sel.map(c => flat.findIndex(r => r.cue.id === c.id)));
      const after = flat.slice(lastIdx + 1).find(r => !sel.some(s => s.id === r.cue.id || M.isAncestor(s, r.cue)));
      for (const c of sel) { [c, ...M.descendants(c)].forEach(d => this.pb('stop', { id: d.id })); M.removeFromTree(this.show.cues, c.id); }
      this.selection = new Set(after ? [after.cue.id] : []);
      if (!this.find(this.playhead)) this.playhead = after ? after.cue.id : null;
      this.afterStructure();
    }
    topLevelSelection() {
      const sel = this.selectedCues();
      return sel.filter(c => !sel.some(o => o !== c && M.isAncestor(o, c)));
    }
    cloneCue(c) {
      const copy = JSON.parse(JSON.stringify(c));
      M.walk([copy], x => { x.id = M.newId(); });
      return copy;
    }
    duplicate() {
      const sel = this.topLevelSelection();
      if (!sel.length) return;
      let n = parseFloat(M.nextNumber(this.show.cues));
      const copies = sel.map(c => { const k = this.cloneCue(c); M.walk([k], x => { if (x.number) x.number = String(n++); }); return k; });
      this.insertCues(copies, { after: sel[sel.length - 1] });
    }
    // Exact copy: every setting of the cue(s), including the current VST plug-in state.
    // Ctrl+F: a small bar that selects matching cues; Enter / Shift+Enter move between them, Esc closes.
    openFind() {
      document.querySelectorAll('.find-bar').forEach(b => b.remove());
      const inp = h('input', { type: 'text', placeholder: 'Find cue: number, name, notes, file…', style: 'width:260px' }), cnt = h('span', { class: 'dim', style: 'margin-left:8px' });
      const bar = h('div', { class: 'find-bar', style: 'position:fixed;top:40px;right:16px;z-index:50;background:var(--panel,#15171c);border:1px solid var(--line,#333);padding:6px 8px;display:flex;align-items:center;gap:4px' }, inp, cnt);
      let hits = [], at = -1;
      const show = () => { const id = hits[at]; cnt.textContent = hits.length ? `${at + 1} / ${hits.length}` : (inp.value ? 'no match' : ''); if (!id) return; this.selection = new Set([id]); this.anchor = id; this.renderListClasses(); this.inspector.render(); const el = this.rows && this.rows.get && this.rows.get(id); if (el && el.tr && el.tr.scrollIntoView) el.tr.scrollIntoView({ block: 'nearest' }); };
      inp.addEventListener('input', () => { hits = M.findCues(this.show.cues, inp.value); at = hits.length ? 0 : -1; show(); });
      inp.addEventListener('keydown', (ev) => { ev.stopPropagation(); if (ev.key === 'Escape') bar.remove(); else if (ev.key === 'Enter' && hits.length) { at = (at + (ev.shiftKey ? hits.length - 1 : 1)) % hits.length; show(); } });
      document.body.append(bar); inp.focus();
    }
    async copy() {
      if (this.cartEdit()) return this.cartEdit().copySquares();
      const sel = this.topLevelSelection();
      if (!sel.length) return;
      await this.vst.collectStates();
      this.clipboard = JSON.stringify(sel); this.copiedProps = M.propsOf(sel[0]);
      this.toast(`Copied ${sel.length} cue${sel.length > 1 ? 's' : ''}`);
    }
    paste() {
      if (this.cartEdit()) { this.cartEdit().pasteSquares(); return; }
      if (!this.clipboard) { this.toast('Nothing copied yet'); return; }
      let n = parseFloat(M.nextNumber(this.show.cues));
      const cues = JSON.parse(this.clipboard).map(c => { const k = this.cloneCue(c); M.walk([k], x => { if (x.number) x.number = String(n++); }); return k; });
      this.insertCues(cues);
      M.walk(cues, c => { if (c.vst && c.vst.slots.length) this.vst.ensure(c); });
      this.preloadLoops(cues);
      this.toast(`Pasted ${cues.length} cue${cues.length > 1 ? 's' : ''}`);
    }
    groupSelected() {
      const sel = this.topLevelSelection();
      if (!sel.length) return;
      this.snapshot('Group cues');
      const first = sel[0];
      const list = M.siblings(this.show.cues, first.id);
      const group = M.createCue('group', { number: M.nextNumber(this.show.cues), name: 'Group' });
      list.splice(list.indexOf(first), 0, group);
      for (const c of sel) { M.removeFromTree(this.show.cues, c.id); group.children.push(c); }
      this.selection = new Set([group.id]);
      this.afterStructure();
    }
    ungroup() {
      const groups = this.selectedCues().filter(c => c.type === 'group');
      if (!groups.length) return;
      this.snapshot('Ungroup');
      for (const g of groups) {
        const list = M.siblings(this.show.cues, g.id);
        this.pb('stop', { id: g.id });
        list.splice(list.indexOf(g), 1, ...g.children);
      }
      this.selection = new Set(groups.flatMap(g => g.children.map(c => c.id)));
      this.afterStructure();
    }
    renumber() {
      this.snapshot('Renumber cues');
      let n = 1;
      M.walk(this.show.cues, c => { c.number = String(n++); });
      this.afterStructure();
    }
    moveCues(ids, target, pos) {
      const moving = this.topLevelSelection().filter(c => ids.includes(c.id));
      if (!moving.length || moving.some(c => c.id === target.id || M.isAncestor(c, target))) return;
      this.snapshot('Move cues');
      for (const c of moving) M.removeFromTree(this.show.cues, c.id);
      if (pos === 'into') { target.children.push(...moving); target.collapsed = false; }
      else {
        const list = M.siblings(this.show.cues, target.id);
        list.splice(list.indexOf(target) + (pos === 'after' ? 1 : 0), 0, ...moving);
      }
      this.afterStructure();
    }

    // ---------- rendering ----------
    renderAll() {
      this.cartModes = {}; this.syncModes(); this.loopAllCues = new Set(); // per-cart MULTIPLAY / LOOP ALL start off for a newly opened show
      this.renderList(); this.inspector.render(); this.renderStandby(); this.renderOscBadge(); this.renderOutputsBadge(); this.updateTitle(); this.renderEscMode();
      this.cartViews.forEach(v => { if (!v.cart || !this.show.carts.includes(v.cart)) v.cartId = this.show.carts[0].id; v.sel = null; });
      this.refreshCarts(true); this.renderSideNav(); this.renderStatus();
    }

    renderList() {
      const body = $('cueBody');
      body.innerHTML = '';
      this.rows.clear();
      const flat = M.flatten(this.show.cues);
      $('emptyHint').classList.toggle('hidden', flat.length > 0);
      for (const { cue, depth } of flat) {
        const tr = h('tr', { class: 'cue', draggable: this.page === 'edit' ? 'true' : 'false' });
        tr.dataset.id = cue.id;
        const td = (cls) => h('td', { class: cls });
        const cells = { ph: td('c-ph'), st: td('c-st'), num: td('c-num'), type: td('c-type'), name: td('c-name'), tgt: td('c-tgt'), pre: td('c-time'), act: td('c-time'), post: td('c-time'), cont: td('c-cont'), key: td('c-key') };
        // Each cell's content lives in a size-contained box: a timer tick, status icon or playhead arrow then
        // re-lays out just that box, not the whole table (with 2000 cues: 0.7 ms instead of ~85 ms per change).
        const box = {};
        for (const [k, c] of Object.entries(cells)) { box[k] = h('div', { class: 'cb' }); c.append(box[k]); tr.append(c); }
        const bar = h('div', { class: 'bar', style: 'width:0' });
        cells.name.append(bar);
        this.rows.set(cue.id, { tr, cells, box, bar, depth });
        this.renderRow(cue);
        body.append(tr);
      }
      this.renderListClasses();
      this.runsDirty = true;
    }

    renderRow(cue) {
      const row = this.rows.get(cue.id);
      if (!row) return;
      const { cells, box, depth } = row;
      const type = M.TYPES[cue.type];
      const set = (k, t) => { if (box[k].textContent !== t || box[k].children.length) box[k].textContent = t; };
      set('num', cue.number || '');
      const th = this.thumbFor(cue);
      box.type.textContent = '';
      if (th) box.type.append(h('img', { class: 'thumb', src: th, alt: '', draggable: 'false' }));
      else box.type.append(h('span', { class: 'ico' }, Icon(type.icon, 15)));
      cells.type.title = type.label;
      const name = box.name;
      name.textContent = '';
      const colr = cue.color2 && this.played.has(cue.id) ? cue.color2 : cue.color;
      if (colr) name.prepend(h('span', { class: 'colorbar', style: `background:var(--c-${colr})` }));
      name.append(h('span', { class: 'indent', style: `width:${depth * 18}px` }));
      if (cue.type === 'group') {
        name.append(h('span', { class: 'twisty', onclick: (e) => { e.stopPropagation(); cue.collapsed = !cue.collapsed; this.renderList(); } }, cue.collapsed ? '▸' : '▾'));
      }
      name.append(document.createTextNode(cue.name || ''));
      if (cue.notes) name.append(h('span', { class: 'notes' }, cue.notes.split('\n')[0]));
      cells.name.title = cue.notes || cue.name;
      let tgt = '';
      if (cue.file) tgt = cue.file.split(/[\\/]/).pop();
      else if (type.target) { const t = this.find(cue.target); tgt = t ? `→ ${t.number ? t.number + ' · ' : ''}${t.name}` : (cue.type === 'stop' || cue.type === 'pause' ? '→ all cues' : '→ (no target)'); }
      else if (cue.type === 'group') tgt = `${{ sequence: 'Sequence', playlist: cue.playlistShuffle ? 'Shuffled playlist' : 'Playlist', first: 'Start first, enter', firstonly: 'Start first', random: 'Random one' }[cue.mode] || 'Together'} · ${cue.children.length} cues`;
      else if (cue.type === 'text') tgt = `“${cue.text.split('\n')[0]}”`;
      else if (cue.type === 'timer') tgt = this.timerDesc(cue);
      if (cue.type === 'video' || cue.type === 'image' || cue.type === 'text' || cue.type === 'timer') {
        const o = this.show.settings.outputs.find(x => x.id === cue.output);
        if (o && this.show.settings.outputs.length > 1) tgt += `  ⟶ ${o.name}`;
      }
      const conv = this.media && this.media.progress.get(cue.id);
      if (conv != null) tgt = `Converting ${Math.round(conv * 100)}% · ${tgt}`;
      set('tgt', tgt); if (cells.tgt.title !== (cue.file || tgt)) cells.tgt.title = cue.file || tgt;
      row.tr.classList.toggle('missing', this.missing.has(cue.id));
      row.tr.classList.toggle('disarmed', !cue.armed);
      set('pre', cue.preWait > 0 ? M.fmtTime(cue.preWait) : '');
      set('act', this.durationText(cue));
      set('post', cue.continueMode === 'auto-continue' && cue.postWait > 0 ? M.fmtTime(cue.postWait) : '');
      set('cont', { none: '', 'auto-continue': '↓', 'auto-follow': '⇓' }[cue.continueMode]); if (cue.linkNext) box.cont.append(Icon('link', 12));
      cells.cont.title = { none: '', 'auto-continue': 'Auto-continue', 'auto-follow': 'Auto-follow' }[cue.continueMode] + (cue.linkNext ? ' Linked to next' : '');
      set('key', cue.hotkey || '');
    }

    // Still thumbnail for video / image cues: one JPEG per video file, made once by FFmpeg and cached.
    thumbFor(cue) {
      if (!cue.file || this.missing.has(cue.id)) return null;
      if (cue.type === 'image') return M.fileUrl(cue.file);
      if (cue.type !== 'video' || !this.thumbs) return null;
      const t = this.thumbs.get(cue.file);
      if (t !== undefined) return t || null;
      this.thumbs.set(cue.file, '');
      const file = cue.file;
      const at = (cue.start || 0) + (cue.duration ? Math.min(10, cue.duration * 0.1) : 1);
      sp.mediaThumb(file, at).then(p => {
        this.thumbs.set(file, p ? M.fileUrl(p) : null);
        if (!p) return;
        M.walk(this.show.cues, c => { if (c.file === file) this.renderRow(c); });
        clearTimeout(this.thumbRefresh);
        this.thumbRefresh = setTimeout(() => { this.cartViews.forEach(v => v.renderGrid()); if (this.inspector.tab === 'basics' && !$('inspector').contains(document.activeElement)) this.inspector.render(); }, 150);
      });
      return null;
    }

    durationText(cue) {
      if (cue.type === 'video' || cue.type === 'audio') {
        if (!cue.duration) return '';
        if (cue.loops === 0) return '∞';
        const end = cue.end > 0 && cue.end < cue.duration ? cue.end : cue.duration;
        return M.fmtTime(Math.max(0, end - (cue.start || 0)) / (cue.rate || 1) * (cue.loops || 1));
      }
      if (['wait', 'fade', 'midifile', 'timecode'].includes(cue.type) || (['image', 'text'].includes(cue.type) && cue.duration > 0)) return M.fmtTime(cue.duration);
      if (['image', 'text'].includes(cue.type)) return 'hold';
      if (cue.type === 'timer') return cue.timerMode === 'down' ? M.fmtTime(cue.timerFrom || 0) : cue.timerMode === 'up' ? '∞' : '';
      return '';
    }
    // List "Target" text for a timer cue: what it counts and what happens at zero.
    timerDesc(cue) {
      const end = { hold: 'holds 0', overtime: 'then overtime', message: 'then message', stop: 'then stops' }[cue.timerEnd] || '';
      if (cue.timerMode === 'up') return 'Count up (stopwatch)';
      if (cue.timerMode === 'until') return `Count down to ${cue.timerUntil || '—'} · ${end}`;
      return `Count down ${M.fmtTimer(cue.timerFrom || 0, { timerFormat: 'auto' })} · ${end}`;
    }
    // +/- on a timer: live if it is running, otherwise its start value (count-down timers).
    timerAdd(cue, secs) {
      if (!secs) return;
      if (this.rs.get(cue.id)) { this.pb('adjustTimer', { id: cue.id, secs }); return; } // running (by the last snapshot): live; else it edits the start value
      if (cue.timerMode === 'down') this.editMany([cue], { timerFrom: Math.max(0, (cue.timerFrom || 0) + secs) });
    }

    renderListClasses() {
      for (const [id, row] of this.rows) {
        row.tr.classList.toggle('sel', this.selection.has(id));
        row.tr.classList.toggle('playhead', this.playhead === id);
      }
    }

    scrollToRow(id) {
      const row = this.rows.get(id);
      if (row) row.tr.scrollIntoView({ block: 'nearest' });
    }

    renderStandby() {
      const cue = this.find(this.playhead);
      const nm = cue ? `${cue.number ? cue.number + ' · ' : ''}${cue.name}` : '— end of list —', nt = cue ? (cue.notes || '') : '';
      if ($('standbyName').textContent !== nm) $('standbyName').textContent = nm;
      if ($('standbyNotes').textContent !== nt) $('standbyNotes').textContent = nt;
      // Full text on hover (it is cut with … when long, so the buttons never move).
      $('standbyName').title = cue ? $('standbyName').textContent + (cue.notes ? '\n' + cue.notes : '') : '';
      $('standbyNotes').title = cue && cue.notes ? cue.notes : '';
    }

    renderOscBadge() {
      const b = $('oscBadge'), s = this.oscStatus;
      const open = s.running && (s.bindAddress || '0.0.0.0') === '0.0.0.0' && !(((this.prefs || {}).osc || {}).allow || []).length;
      b.className = 'badge ' + (s.running ? (open ? 'warn' : 'ok') : s.error ? 'err' : '');
      b.textContent = s.running ? `OSC :${s.port}${s.rejected ? ` (${s.rejected} rejected)` : ''}` : 'OSC off';
      b.title = s.running ? `Listening for OSC on ${s.bindAddress || '0.0.0.0'}:${s.port}` + (open ? ' - open to any sender on the network; set Allowed senders in Settings > OSC' : '') + (s.rejected ? `\n${s.rejected} packet(s) rejected from senders not on the allow list` : '') : (s.error || 'OSC disabled');
    }
    // No separate Outputs badge: the gear opens Settings (Video Outputs first) and turns amber
    // when a test pattern or corner-pin editing is still on.
    renderOutputsBadge() {
      if (this.preview) this.preview.refresh(); // outputs opened / closed → preview thumbnails follow
      const b = $('settingsBtn'); if (!b) return;
      const pat = this.outputs.anyPattern(), pin = !!this.outputs.pinEditing;
      const open = this.show.settings.outputs.filter(o => this.outputs.isOpen(o.id)).length;
      b.classList.toggle('warn', pat || pin);
      b.innerHTML = Icon.html('gear', 14) + (pat || pin ? ' !' : '');
      b.title = pat ? 'A test pattern is on — Settings › Video Outputs (or Show › Test Pattern › Off)' : pin ? 'Corner-pin editing is on' : `Settings (Ctrl+,) — outputs ${open}/${this.show.settings.outputs.length} open`;
    }
    // Video black button + output badge (test pattern / corner-pin editing warnings).
    renderBlack() {
      const b = $('blackBtn');
      b.classList.toggle('on', this.outputs.black);
      b.replaceChildren(Icon.label('black', this.outputs.black ? 'BLACK ON' : 'Video Black'));
      this.renderOutputsBadge();
    }

    // A cue started / stopped: only the rows of cues that are (or just were) playing need redrawing.
    // (runsDirty = redraw every row: new list, Reset Cues, relink…)
    onRunsChanged() { this.runsChanged = true; }

    statusText(run) {
      if (!run) return { cls: '', icon: '' };
      const map = { prewait: ['prewait', 'hourglass'], running: ['running', 'start'], paused: ['paused', 'pause'], holding: ['holding', 'stop'], stopping: ['stopping', 'fade'] };
      const [cls, icon] = map[run.state] || ['running', 'start'];
      return { cls, icon };
    }

    timeFor(run) {
      const t = Engine.view(run, performance.now() / 1000);
      const cue = run; // snapshot carries type / timeDisplay / timer warn fields, so a run outlives its cue leaving the tree
      if (t.phase === 'prewait') return { text: '-' + M.fmtTime(Math.max(0, t.remaining)), frac: 0, remaining: t.remaining, finite: true };
      const finite = isFinite(t.total);
      const frac = finite && t.total > 0 ? Math.min(1, t.elapsed / t.total) : (t.loopPos ?? 0);
      // Always real booleans: classList.toggle(x, undefined) FLIPS the class every frame (the red/white flicker
      // on untimed text / image / wait cues, whose timing() has no `infinite` field).
      const showRemain = cue.timeDisplay !== 'elapsed' && !!(finite || t.infinite);
      const text = showRemain ? '-' + M.fmtTime(Math.max(0, t.remaining)) : M.fmtTime(t.elapsed);
      const r = { text, frac, remaining: t.remaining, finite: !!(finite || t.infinite), countdown: showRemain };
      // Timer cues: the operator's timers turn orange / red at the cue's own warning / critical times.
      if (cue.type === 'timer') r.tw = { warn: cue.timerWarnOn ? cue.timerWarnAt : -1, crit: cue.timerCritOn ? cue.timerCritAt : 0 };
      return r;
    }

    // Countdown warning: the same orange / red on every timer (header, list, active cues, cart, pop-out).
    warnLevel(tm) {
      if (!tm || !tm.countdown || !tm.finite) return '';
      if (tm.tw) return tm.remaining <= tm.tw.crit ? 'crit' : tm.remaining <= tm.tw.warn ? 'warn' : '';
      const warn = this.show.settings.warnAt || 10;
      return tm.remaining <= warn / 2 ? 'crit' : tm.remaining <= warn ? 'warn' : '';
    }
    frame() {
      if (!this.link) { this.snap = this.engine.state(); this.rs = new Map(this.snap.runs.map(r => [r.id, r])); } // split: onState() keeps them current
      if (this.playheadDirty) {
        this.playheadDirty = false;
        this.renderListClasses();
        this.renderStandby();
        if (this.uiDirty) { this.uiDirty = false; this.inspector.render(); if (this.playhead) this.scrollToRow(this.playhead); }
      }
      const runs = this.snap.runs;
      if (this.runsDirty || this.runsChanged) {
        const live = new Set(this.rs.keys());
        const ids = this.runsDirty || !this.prevLive ? this.rows.keys() : new Set([...live, ...this.prevLive]);
        this.runsDirty = false; this.runsChanged = false; this.prevLive = live;
        for (const id of ids) {
          const row = this.rows.get(id); if (!row) continue;
          const run = this.rs.get(id);
          const { cls, icon } = this.statusText(run);
          const missing = this.missing.has(id);
          row.tr.classList.toggle('played', this.played.has(id) && !run);
          row.box.st.innerHTML = '';
          row.box.st.append(h('span', { class: 'st ' + (missing && !run ? 'broken' : cls), title: missing ? 'File missing' : (run ? run.state : '') }, missing && !run ? '!' : (icon ? Icon(icon, 13) : '')));
          if (!run) { row.bar.style.width = '0'; row.box.act.classList.remove('live', 't-warn', 't-crit'); row.box.pre.classList.remove('live'); const c = this.find(id); if (c) this.renderRow(c); }
        }
        this.renderActivePanel(runs);
      }
      for (const run of runs) {
        const row = this.rows.get(run.id);
        const tm = this.timeFor(run);
        if (row) {
          row.bar.style.width = `${tm.frac * 100}%`;
          const b = row.box;
          if (run.state === 'prewait') { if (b.pre.textContent !== tm.text) b.pre.textContent = tm.text; b.pre.classList.add('live'); }
          else { if (b.act.textContent !== tm.text) b.act.textContent = tm.text; b.act.classList.add('live'); b.pre.classList.remove('live'); }
          const wl = this.warnLevel(tm); b.act.classList.toggle('t-warn', wl === 'warn'); b.act.classList.toggle('t-crit', wl === 'crit');
        }
        const ar = this.activeEls && this.activeEls.get(run.id);
        if (ar) { if (ar.tm.textContent !== tm.text) ar.tm.textContent = tm.text; ar.prog.style.width = `${tm.frac * 100}%`; const wl = this.warnLevel(tm); ar.tm.classList.toggle('t-warn', wl === 'warn'); ar.tm.classList.toggle('t-crit', wl === 'crit'); }
      }
      // Big timer: most recently started cue that has a duration.
      const feat = runs.filter(r => ['video', 'audio', 'wait', 'midifile', 'timecode', 'image', 'text', 'timer', 'group', 'fade'].includes(r.type) && r.state !== 'stopping')
        .sort((a, b) => b.startedAt - a.startedAt)[0];
      const big = $('bigTimer');
      if (feat) {
        const tm = this.timeFor(feat);
        if (big.textContent !== tm.text) big.textContent = tm.text;
        const wl = this.warnLevel(tm);
        big.classList.toggle('warn', wl === 'warn');
        big.classList.toggle('crit', wl === 'crit');
        const lab = `${feat.state === 'paused' ? 'PAUSED · ' : feat.state === 'holding' ? 'HOLD · ' : ''}${feat.number ? feat.number + ' · ' : ''}${feat.name}`;
        if ($('bigTimerLabel').textContent !== lab) { $('bigTimerLabel').textContent = lab; $('bigTimerLabel').title = lab; }
      } else {
        if (big.textContent !== '--:--.-') big.textContent = '--:--.-';
        big.classList.remove('warn', 'crit');
        if ($('bigTimerLabel').textContent !== 'No active cue') $('bigTimerLabel').textContent = 'No active cue';
      }
      this.headerMeters(runs, feat);
      if (this.scrub) this.scrub.tick();
      this.bigTimerText = feat ? `${big.textContent}  ${$('bigTimerLabel').textContent}` : '';
      for (const v of this.cartViews) v.tick();
      const anyPaused = runs.some(r => r.state === 'paused');
      $('pauseBtn').classList.toggle('on', anyPaused);
      const pt = anyPaused ? 'resume' : 'pause';
      if ($('pauseBtn').dataset.s !== pt) { $('pauseBtn').dataset.s = pt; $('pauseBtn').replaceChildren(Icon.label(anyPaused ? 'start' : 'pause', anyPaused ? 'Resume All' : 'Pause All')); }
      this.inspector.tickLive();
    }

    // Header: thin progress line for the cue on the big timer, and a level meter (loudest playing cue, after its
    // fader) with meter-like ballistics and a 1.5 s peak hold. Transform / clip only: no layout work at 30 fps.
    headerMeters(runs, feat) {
      const bar = this.hdrProgBar || (this.hdrProgBar = document.querySelector('#hdrProg i'));
      if (bar) {
        const tm = feat ? this.timeFor(feat) : null;
        const f = tm && isFinite(tm.frac) ? Math.max(0, Math.min(1, tm.frac)) : 0;
        const tf = `scaleX(${f.toFixed(4)})`;
        if (bar.style.transform !== tf) bar.style.transform = tf;
        const st = this.warnLevel(tm);
        if (bar.dataset.s !== st) { bar.dataset.s = st; bar.className = st; }
      }
      const m = this.hdrMeterEls || (this.hdrMeterEls = { fill: document.querySelector('#hdrMeter .hm-fill'), peak: document.querySelector('#hdrMeter .hm-peak'), lvl: 0, pk: 0, pkT: 0 });
      if (!m.fill) return;
      let peak = 0;
      for (const r of runs) { if (!r.hasG || r.state === 'paused') continue; const p = r.peak; if (p > peak) peak = p; }
      const db = peak > 0 ? 20 * Math.log10(peak) : -90, lvl = Math.max(0, Math.min(1, (db + 60) / 60));
      m.lvl = lvl > m.lvl ? lvl : Math.max(lvl, m.lvl - 0.025);        // instant rise, smooth fall
      const now = performance.now();
      if (lvl >= m.pk || now - m.pkT > 1500) { m.pk = lvl; m.pkT = now; }
      const clip = `inset(${((1 - m.lvl) * 100).toFixed(1)}% 0 0 0)`;
      if (m.fill.style.clipPath !== clip) m.fill.style.clipPath = clip;
      const py = `translateY(${((1 - m.pk) * 100).toFixed(1)}%)`;
      if (m.peak.style.transform !== py) { m.peak.style.transform = py; m.peak.style.opacity = m.pk > 0.02 ? '1' : '0'; }
    }

    renderActivePanel(runs) {
      const list = $('activeList');
      list.innerHTML = '';
      this.activeEls = new Map();
      const sorted = [...runs].sort((a, b) => a.startedAt - b.startedAt);
      if (!sorted.length) list.append(h('div', { class: 'arun', style: 'color:var(--dim)' }, 'Nothing playing'));
      for (const run of sorted) {
        const tm = h('span', { class: 'tm' });
        const prog = h('div');
        const c = { id: run.cueId, type: run.type, name: run.name, number: run.number, loops: run.loops };
        const el = h('div', { class: 'arun ' + run.state },
          h('div', { class: 'top' },
            h('span', { class: 'aico' }, Icon(M.TYPES[c.type].icon, 14)),
            h('span', { class: 'nm', title: c.name }, `${c.number ? c.number + ' · ' : ''}${c.name}`),
            tm,
            h('button', { title: 'Pause / resume', onclick: () => this.pb('togglePause', { id: c.id }) }, Icon(run.state === 'paused' ? 'start' : 'pause', 12)),
            h('button', { title: 'Stop', onclick: () => this.pb('stop', { id: c.id }) }, Icon('stop', 12))),
          h('div', { class: 'prog' }, prog),
          h('div', { class: 'sub' }, `${run.state}${c.loops === 0 ? ' · looping' : ''}${run.devamped ? ' · devamped' : ''}`));
        el.addEventListener('dblclick', () => this.setPlayhead(c.id));
        list.append(el);
        this.activeEls.set(run.id, { tm, prog });
      }
    }

    // ---------- periodic ----------
    slowTick() {
      const d = new Date();
      const hms = d.toTimeString().slice(0, 8);
      if ($('wallClock').textContent !== hms) $('wallClock').textContent = hms;
      if (this.link) this.syncAux(); else this.tr.wallClockTick(d); // split: wall-clock triggers run in the playback window
      if (!this.link) this.sendFeedback(); // split: the playback window sends OSC feedback
      this.renderStatus();
      // Keep the display (and PC) awake on the Show page or while anything plays.
      const s = this.show.settings;
      const awake = s.preventSleep !== false && (this.page === 'show' || !!(this.snap && this.snap.runs.length));
      if (awake !== this.awake) { this.awake = awake; sp.powerBlock(awake); }
      // Standby video ready on its output (paused on its first frame) for an instant start.
      this.pb('syncPreloads', { ids: s.preloadVideo !== false ? this.preloadTargets().filter(Boolean).map(c => c.id) : [] });
    }
    preloadTargets() {
      const out = [this.find(this.playhead)];
      for (const v of this.cartViews) {
        if (v.sel == null || !v.cart || (this.page !== 'show' && !v.popout)) continue;
        const b = v.cart.buttons[v.sel]; if (b) out.push(this.find(b.cueId));
      }
      return out;
    }

    sendFeedback() {
      if (!this.oscStatus.running) return;
      const runs = this.snap ? this.snap.runs : [];
      const ph = this.find(this.playhead);
      const feat = runs.filter(r => r.state !== 'stopping' && !['start', 'stop', 'pause', 'goto', 'devamp', 'memo', 'midi', 'network', 'arm', 'disarm', 'load', 'retarget', 'reset'].includes(r.type)).sort((a, b) => b.startedAt - a.startedAt)[0];
      const tm = feat ? Engine.view(feat, performance.now() / 1000) : null;
      const vals = {
        '/showplayer/playhead/number': ph ? ph.number : '',
        '/showplayer/playhead/name': ph ? ph.name : '',
        '/showplayer/active/number': feat ? feat.number : '',
        '/showplayer/active/name': feat ? feat.name : '',
        '/showplayer/active/elapsed': tm ? M.fmtTime(tm.elapsed, false) : '',
        '/showplayer/active/remaining': tm && isFinite(tm.remaining) ? M.fmtTime(Math.max(0, tm.remaining), false) : '',
        '/showplayer/active/count': runs.length,
        '/showplayer/state': runs.some(r => r.state === 'paused') ? 'paused' : runs.length ? 'playing' : 'idle',
        '/showplayer/blackout': this.outputs.black ? 1 : 0,
      };
      const force = !this.lastFullFeedback || Date.now() - this.lastFullFeedback > 5000;
      if (force) this.lastFullFeedback = Date.now();
      const msgs = [];
      for (const [k, v] of Object.entries(vals)) if (force || this.feedbackCache[k] !== v) { this.feedbackCache[k] = v; msgs.push([k, v]); }
      if (msgs.length) sp.oscFeedback(msgs);
    }

    // ---------- OSC ----------
    handleOsc(m) { this.pb('osc', { address: m.address, args: m.args, write: m.write, from: m.from }); }
    goFromNumber(num) { this.pb('goNum', { num }); }

    // A cue's hotkey follows the same MULTIPLAY rules as clicking it: if the cue is a square of the cart on screen
    // (or of the pop-out cart that has focus), it acts like a click on that square (that cart's MULTIPLAY, the
    // square's click behaviour); otherwise like GO from the list (list MULTIPLAY, Crossfade / Fade to black kept).
    hotkeyFire(cue, popView) {
      const cv = popView || (this.view === 'cart' ? this.cartView : null);
      if (cv && cv.cart) {
        const idx = Object.keys(cv.cart.buttons).find(k => cv.cart.buttons[k].cueId === cue.id);
        if (idx != null) { this.cartFire(cv.cart.buttons[idx], cue, cv, +idx); return; }
      }
      this.pb('fireOrResume', { id: cue.id });
    }

    // ---------- keyboard ----------
    onKeyDown(e, popView) {
      if (this.inspector.listening) return;
      const tag = (e.target && e.target.tagName) || '';
      const typing = ['INPUT', 'TEXTAREA', 'SELECT'].includes(tag) && !(tag === 'INPUT' && ['checkbox', 'range', 'button'].includes(e.target.type));
      if (e.key === 'Escape') { e.preventDefault(); if (typing) e.target.blur(); if (!$('modalBack').classList.contains('hidden')) { this.closeModal(); return; } if (typing) return; this.pb('panic'); return; }
      if (typing) return;
      if (!$('modalBack').classList.contains('hidden')) return;
      if ((e.ctrlKey || (IS_MAC && e.metaKey)) && e.key.toLowerCase() === 'f' && this.page === 'edit') { e.preventDefault(); this.openFind(); return; }
      const name = App.keyName(e);
      let hot = null;
      M.walk(this.show.cues, c => { if (c.hotkey && c.hotkey === name) { hot = c; return false; } });
      if (hot) { e.preventDefault(); this.hotkeyFire(hot, popView); return; }
      // The Show page is for running the show: no editing shortcuts.
      const mod = e.ctrlKey || (IS_MAC && e.metaKey); // ⌘ on macOS
      if (this.page === 'show' && (mod || e.key === 'Delete' || e.key === 'Backspace')) return;
      if (mod) {
        const k = e.key.toLowerCase();
        if (k === 'z') { e.preventDefault(); this.undo(); }
        else if (k === 'y') { e.preventDefault(); this.redo(); }
        else if (k === 'c') { e.preventDefault(); this.copy(); }
        else if (k === 'x') { e.preventDefault(); this.copy().then(() => this.deleteSelected()); }
        else if (k === 'v') { e.preventDefault(); this.paste(); }
        else if (k === 'a') { e.preventDefault(); this.selection = new Set(M.flatten(this.show.cues).map(r => r.cue.id)); this.renderListClasses(); this.inspector.render(); }
        return;
      }
      switch (e.key) {
        // In a cart (main window or pop-out) Space and the arrows work on the selected square.
        case ' ': case 'ArrowDown': case 'ArrowUp': case 'ArrowLeft': case 'ArrowRight': {
          const cv = popView || (this.view === 'cart' ? this.cartView : null);
          if (cv) { e.preventDefault(); this.cartKey(cv, e.key); return; }
          if (e.key === ' ') { e.preventDefault(); this.go(); }
          else if (e.key === 'ArrowDown') { e.preventDefault(); this.movePlayhead(1); }
          else if (e.key === 'ArrowUp') { e.preventDefault(); this.movePlayhead(-1); }
          else this.groupKey(e.key);
          break;
        }
        case 'Delete': case 'Backspace': e.preventDefault(); this.deleteSelected(); break;
        case 'p': case 'P': this.pb('togglePauseAll'); break;
        case 'b': case 'B': this.outputs.setBlack(!this.outputs.black); break;
      }
    }
    groupKey(key) {
      const c = this.find(this.playhead);
      if (!c || c.type !== 'group') return;
      if (key === 'ArrowRight' && c.collapsed) { c.collapsed = false; this.renderList(); }
      if (key === 'ArrowLeft' && !c.collapsed) { c.collapsed = true; this.renderList(); }
    }
    cartKey(cv, key) {
      const cart = cv.cart, total = cart.cols * cart.rows;
      if (key === ' ') {
        if (cv.sel == null) { this.toast('Select a square first (click it), then Space plays / stops it.'); return; }
        const b = cart.buttons[cv.sel], cue = b && this.find(b.cueId);
        if (cue) this.cartFire(b, cue, cv, cv.sel);
        return;
      }
      let i = cv.sel == null ? 0 : cv.sel;
      if (cv.sel != null) {
        if (key === 'ArrowRight') i = Math.min(total - 1, i + 1);
        if (key === 'ArrowLeft') i = Math.max(0, i - 1);
        if (key === 'ArrowDown') i = Math.min(total - 1, i + cart.cols);
        if (key === 'ArrowUp') i = Math.max(0, i - cart.cols);
      }
      cv.select(i, { quiet: this.page !== 'edit' || cv.popout });
    }

    // ---------- UI wiring ----------
    buildToolbar() {
      const tb = $('toolbar');
      const btn = (icon, label, fn, title) => tb.append(h('button', { onclick: fn, title: title || label }, h('span', { class: 'ico' }, Icon(icon, 15)), label));
      const sep = () => tb.append(h('span', { class: 'sep' }));
      btn('plus', 'Media…', async () => { const f = await sp.pickMedia(); if (f.length) this.addFiles(f); }, 'Add video, audio or image files (Ctrl+I) — or drag them onto the list');
      sep();
      for (const t of ['text', 'timer', 'fade', 'wait', 'group', 'start', 'stop', 'pause', 'devamp', 'goto', 'memo', 'midi', 'midifile', 'timecode', 'network', 'arm', 'disarm', 'load', 'retarget', 'reset']) {
        btn(M.TYPES[t].icon, M.TYPES[t].label, () => this.addCue(t), `Add ${M.TYPES[t].label} cue`);
      }
      sep();
      btn('copy', 'Copy', () => this.copy(), 'Copy the selected cue(s) — an exact copy with all settings and plug-in state (Ctrl+C)');
      btn('paste', 'Paste', () => this.paste(), 'Paste copied cue(s) after the selection (Ctrl+V)');
      btn('stack', 'Group sel.', () => this.groupSelected(), 'Group selected cues (Ctrl+G)');
      btn('trash', 'Delete', () => this.deleteSelected(), 'Delete selected cues (Del)');
      sep();
      btn('monitor', 'Open outputs', () => this.outputs.openAll(), 'Open all video output windows');
      btn('tools', 'Media Tools', () => this.media.open(), 'Check formats, convert unsupported files, conform sample rates');
      btn('help', 'Help', () => this.openHelp());
    }

    // Esc / PANIC: 'fade' (fade everything out over the panic time; a second press cuts) or 'cut' (stop at once).
    setEscMode(mode, quiet = false) {
      this.show.settings.escMode = mode === 'cut' ? 'cut' : 'fade';
      if (!quiet) { this.markDirty(); this.toast(mode === 'cut' ? 'Esc / PANIC now CUTS everything at once' : `Esc / PANIC now FADES everything out (${this.show.settings.panicTime ?? 1} s) — press twice to cut`); }
      this.renderEscMode();
    }
    renderEscMode() {
      const cut = this.show.settings.escMode === 'cut', t = this.show.settings.panicTime ?? 1;
      const b = $('panicModeBtn'); if (!b) return;
      b.textContent = cut ? 'CUT' : 'FADE'; b.classList.toggle('cut', cut);
      $('panicBtn').title = cut ? 'Panic (Esc): stop everything at once' : `Panic (Esc): fade everything out over ${t} s — press again during the fade to cut`;
    }
    bindUi() {
      $('stopBtn').addEventListener('click', () => this.pb('hardStop'));
      $('panicBtn').addEventListener('click', () => this.pb('panic'));
      $('panicModeBtn').addEventListener('click', () => this.setEscMode(this.show.settings.escMode === 'cut' ? 'fade' : 'cut'));
      $('pauseBtn').addEventListener('click', () => this.pb('togglePauseAll'));
      $('settingsBtn').addEventListener('click', () => this.openSettings());
      $('resetBtn').addEventListener('click', () => this.resetPlayed());
      $('blackBtn').addEventListener('click', () => this.outputs.setBlack(!this.outputs.black));
      $('listMpBtn').addEventListener('click', () => this.setListMultiplay(!this.listMultiplay));
      $('listEfBtn').addEventListener('click', () => this.setEditFollow(!this.editFollowShow));
      $('listElBtn').addEventListener('click', () => this.setEditLoop(!this.editLoop));
      document.body.classList.add('view-list');
      $('pageEdit').addEventListener('click', () => this.setPage('edit'));
      $('pageShow').addEventListener('click', () => this.setPage('show'));
      $('oscBadge').addEventListener('click', () => this.openSettings('osc'));
      const toggle = (btn, el) => $(btn).addEventListener('click', () => {
        const hidden = $(el).classList.toggle('hidden');
        $(btn).classList.toggle('on', !hidden);
        if (el === 'inspector') $('splitter').classList.toggle('hidden', hidden);
        this.cartView.layout();
      });
      toggle('sbNav', 'sideNav'); toggle('sbInspector', 'inspector'); toggle('sbActive', 'activePanel');
      $('sbScrub').addEventListener('click', () => this.scrub.setCollapsed(!this.scrub.collapsed));
      $('sbPreview').addEventListener('click', () => this.preview.toggle());
      $('sbScrub').classList.toggle('on', !this.scrub.collapsed);
      window.addEventListener('keydown', (e) => this.onKeyDown(e));
      // Space on a focused button should be GO, not "click the button".
      document.addEventListener('keyup', (e) => { if (e.key === ' ' && e.target.tagName === 'BUTTON') e.preventDefault(); });
      document.addEventListener('focusin', (e) => { if (e.target.tagName === 'BUTTON' && !e.target.closest('#modal')) e.target.blur(); });

      const body = $('cueBody');
      body.addEventListener('mousedown', (e) => {
        const tr = e.target.closest('tr.cue'); if (!tr) return;
        const id = tr.dataset.id;
        if (e.shiftKey && this.anchor) {
          const flat = M.flatten(this.show.cues).map(r => r.cue.id);
          const [a, b] = [flat.indexOf(this.anchor), flat.indexOf(id)].sort((x, y) => x - y);
          this.selection = new Set(flat.slice(a, b + 1));
        } else if (e.ctrlKey || (IS_MAC && e.metaKey)) {
          this.selection.has(id) ? this.selection.delete(id) : this.selection.add(id);
          this.anchor = id;
        } else {
          if (!this.selection.has(id) || this.selection.size === 1) this.selection = new Set([id]);
          this.anchor = id;
          this.playhead = id;
          this.renderStandby();
        }
        this.renderListClasses();
        this.inspector.render();
      });
      body.addEventListener('contextmenu', (e) => {
        const tr = e.target.closest('tr.cue'); if (!tr) return;
        const c = this.find(tr.dataset.id); if (!c) return;
        e.preventDefault(); this.listMenu(c, e);
      });
      body.addEventListener('dblclick', (e) => {
        const tr = e.target.closest('tr.cue'); if (!tr) return;
        const c = this.find(tr.dataset.id); if (!c) return;
        this.pb('fire', { id: c.id, solo: 'only', listNext: true }); // its end moves the standby to the next cue
      });
      $('listWrap').addEventListener('mousedown', (e) => { if (e.target.id === 'listWrap' || e.target.id === 'listScroll' || e.target.id === 'emptyHint') { this.selection.clear(); this.renderListClasses(); this.inspector.render(); } });

      // Internal drag to reorder
      let dragIds = null;
      body.addEventListener('dragstart', (e) => {
        const tr = e.target.closest('tr.cue'); if (!tr) return;
        if (!this.selection.has(tr.dataset.id)) { this.selection = new Set([tr.dataset.id]); this.renderListClasses(); this.inspector.render(); }
        dragIds = [...this.selection];
        e.dataTransfer.setData('application/x-showplayer-cues', JSON.stringify(dragIds));
        e.dataTransfer.effectAllowed = 'move';
      });
      body.addEventListener('dragend', () => { dragIds = null; this.clearDropMarks(); });

      const dropPos = (e, tr) => {
        const cue = this.find(tr.dataset.id);
        const r = tr.getBoundingClientRect();
        const y = (e.clientY - r.top) / r.height;
        if (cue && cue.type === 'group' && y > 0.3 && y < 0.7) return 'into';
        return y < 0.5 ? 'before' : 'after';
      };
      let dragDepth = 0;
      document.addEventListener('dragenter', (e) => { if (e.dataTransfer.types.includes('Files')) { dragDepth++; $('dropOverlay').classList.remove('hidden'); } });
      document.addEventListener('dragleave', (e) => { if (e.dataTransfer.types.includes('Files') && --dragDepth <= 0) { dragDepth = 0; $('dropOverlay').classList.add('hidden'); } });
      // Drops handled elsewhere (cart squares) stop propagation, so reset the overlay in the capture phase.
      document.addEventListener('drop', () => { dragDepth = 0; $('dropOverlay').classList.add('hidden'); }, true);
      document.addEventListener('dragend', () => { dragDepth = 0; $('dropOverlay').classList.add('hidden'); }, true);
      document.addEventListener('dragover', (e) => {
        e.preventDefault();
        this.clearDropMarks();
        const tr = e.target.closest && e.target.closest('tr.cue');
        if (tr) tr.classList.add('drop-' + dropPos(e, tr));
        e.dataTransfer.dropEffect = e.dataTransfer.types.includes('Files') ? 'copy' : 'move';
      });
      document.addEventListener('drop', (e) => {
        e.preventDefault();
        dragDepth = 0; $('dropOverlay').classList.add('hidden');
        const tr = e.target.closest && e.target.closest('tr.cue');
        const target = tr ? this.find(tr.dataset.id) : null;
        const pos = tr ? dropPos(e, tr) : 'end';
        this.clearDropMarks();
        if (this.page === 'show') { this.toast('Switch to the EDIT page to add or move cues.'); return; }
        if (e.dataTransfer.files && e.dataTransfer.files.length) {
          const paths = [...e.dataTransfer.files].map(f => sp.pathForFile(f)).filter(Boolean);
          let opts = {};
          if (target && pos === 'into') opts = { into: target };
          else if (target && pos === 'after') opts = { after: target };
          else if (target && pos === 'before') {
            const sib = M.siblings(this.show.cues, target.id); const i = sib.indexOf(target);
            opts = i > 0 ? { after: sib[i - 1] } : { after: null, into: M.parentOf(this.show.cues, target.id) || undefined };
            if (i === 0 && !opts.into) { this.addFilesAtStart(paths); return; }
          } else this.selection.clear();
          this.addFiles(paths, opts);
          return;
        }
        const ids = dragIds || JSON.parse(e.dataTransfer.getData('application/x-showplayer-cues') || '[]');
        if (ids.length && target) this.moveCues(ids, target, pos);
        else if (ids.length && !target) {
          const last = this.show.cues[this.show.cues.length - 1];
          if (last && !ids.includes(last.id)) this.moveCues(ids, last, 'after');
        }
      });

      // Inspector splitter
      let startY = 0, startH = 0;
      const move = (e) => { $('inspector').style.height = `${Math.max(140, Math.min(window.innerHeight - 260, startH - (e.clientY - startY)))}px`; };
      $('splitter').addEventListener('mousedown', (e) => {
        startY = e.clientY; startH = $('inspector').offsetHeight;
        window.addEventListener('mousemove', move);
        window.addEventListener('mouseup', () => window.removeEventListener('mousemove', move), { once: true });
      });
    }
    addFilesAtStart(paths) {
      const before = this.show.cues.length;
      this.addFiles(paths, { after: null, into: { children: this.show.cues } }).then(() => {
        // insertCues appended to the root; move them to the front.
        const added = this.show.cues.splice(before);
        this.show.cues.unshift(...added);
        this.renderList();
      });
    }
    clearDropMarks() { document.querySelectorAll('.drop-before,.drop-after,.drop-into').forEach(el => el.classList.remove('drop-before', 'drop-after', 'drop-into')); }

    async refreshDevices() {
      try {
        const devs = await navigator.mediaDevices.enumerateDevices();
        this.audioDevices = devs.filter(d => d.kind === 'audiooutput');
        window.noteSinkLabels(this.audioDevices);
      } catch (e) { this.audioDevices = []; }
    }

    // ---------- menu ----------
    menu(cmd, arg) {
      const typing = ['INPUT', 'TEXTAREA'].includes(document.activeElement && document.activeElement.tagName);
      switch (cmd) {
        case 'new': this.newShow(); break;
        case 'open': this.open(); break;
        case 'open-path': this.open(arg); break;
        case 'save': this.save(false); break;
        case 'save-as': this.save(true); break;
        case 'import': sp.pickMedia().then(f => f.length && this.addFiles(f)); break;
        case 'duplicate': this.duplicate(); break;
        case 'group': this.groupSelected(); break;
        case 'ungroup': this.ungroup(); break;
        case 'renumber': this.renumber(); break;
        case 'settings': this.openSettings(); break;
        case 'open-outputs': this.outputs.openAll(); break;
        case 'close-outputs': this.outputs.closeAll(); break;
        case 'identify': this.outputs.identify(); break;
        case 'help': this.openHelp(); break;
        case 'page-edit': this.setPage('edit'); break;
        case 'page-show': this.setPage('show'); break;
        case 'media-tools': this.media.open(); break;
        case 'reset-cues': this.resetPlayed(); break;
        case 'preshow': this.preshow.open(); break;
        case 'light-patch': this.lightUi.openPatch(); break;
        case 'light-dash': this.lightUi.openDash(); break;
        case 'ver-save': this.versions.saveVersion(); break;
        case 'ver-list': this.versions.openList(); break;
        case 'tpl-save': this.versions.saveTemplate(); break;
        case 'tpl-insert': this.versions.openTemplates(); break;
        case 'black': this.outputs.setBlack(!this.outputs.black); break;
        case 'pattern': this.outputs.setPatternAll(arg); break;
        case 'relink': this.relinkMissing(); break;
        case 'package': this.packageShow(); break;
        case 'undo': typing ? document.execCommand('undo') : this.undo(); break;
        case 'redo': typing ? document.execCommand('redo') : this.redo(); break;
        case 'copy': typing ? document.execCommand('copy') : this.copy(); break;
        case 'cut': if (typing) document.execCommand('cut'); else this.copy().then(() => this.deleteSelected()); break;
        case 'paste': typing ? document.execCommand('paste') : this.paste(); break;
      }
    }

    // ---------- files ----------
    serialize() { return JSON.parse(JSON.stringify({ ...this.show, app: 'StageBay Media Server', version: 1 })); }
    async confirmDiscard() {
      if (!this.dirty) return true;
      const r = await sp.confirm({ message: 'Save changes to this show?', detail: 'Your changes will be lost if you don\'t save them.', buttons: ['Save', 'Don\'t Save', 'Cancel'] });
      if (r === 2) return false;
      if (r === 0) return !!(await this.save(false));
      return true;
    }
    async newShow() {
      if (!(await this.confirmDiscard())) return;
      this.pb('hardStop');
      this.outputs.closeAll();
      this.show = newShow(); this.syncShow(); this.file = null; this.dirty = false;
      this.selection.clear(); this.playhead = null; this.missing.clear(); this.undoStack = []; this.redoStack = [];
      this.played.clear(); this.preshowAsked = false;
      this.clearRecovery();
      this.renderAll();
    }
    async open(path) {
      if (!(await this.confirmDiscard())) return;
      const r = await sp.openShow(path);
      if (!r) return;
      this.loadShowData(r.data, r.file);
      await this.checkMissing();
      this.renderAll();
      this.toast(`Opened ${r.file.split(/[\\/]/).pop()}`, 'ok');
      this.vst.loadShow();
      this.played.clear();
      this.media.info.clear();
      this.media.check(this.media.mediaCues(), { auto: false });
      this.preloadLoops(this.media.mediaCues());
    }
    async checkMissing() {
      const withFiles = [];
      M.walk(this.show.cues, c => { if (c.file) withFiles.push(c); });
      const exist = await sp.filesExist(withFiles.map(c => c.file));
      this.missing = new Set(withFiles.filter((c, i) => !exist[i]).map(c => c.id));
      if (this.missing.size) this.toast(`${this.missing.size} media file(s) not found — shown in red. File › Relink Missing Media… finds them all in a folder.`, 'error');
    }
    async save(saveAs, { quiet = false } = {}) {
      await this.vst.collectStates();
      const data = this.serialize();
      const file = await sp.saveShow({ file: this.file, data, saveAs });
      if (!file) return null;
      this.file = file; this.dirty = false;
      if (this.show.name === 'Untitled Show') this.show.name = M.baseName(file);
      this.clearRecovery();
      this.versions.keep('Save');
      this.updateTitle();
      if (!quiet) this.toast(`Saved ${file.split(/[\\/]/).pop()}`, 'ok');
      return file;
    }
    async requestClose() {
      // Closing on purpose (saved, or "Don't Save"): no crash-recovery copy needed.
      if (await this.confirmDiscard()) { this.pb('hardStop'); await sp.recoveryClear(); sp.closeConfirmed(); }
    }

    // ---------- modals ----------
    openModal(title, bodyEl, tabs) {
      const m = $('modal');
      m.innerHTML = '';
      m.append(h('header', {}, h('h2', {}, title), h('button', { class: 'sbtn', onclick: () => this.closeModal() }, 'Close')));
      if (tabs) m.append(tabs);
      m.append(bodyEl);
      $('modalBack').classList.remove('hidden');
    }
    closeModal() { $('modalBack').classList.add('hidden'); this.renderList(); this.inspector.render(); this.renderOutputsBadge(); }

    async openSettings(tab = 'outputs') {
      const displays = await sp.listDisplays();
      await this.refreshDevices();
      const prefs = await sp.getPrefs();
      const tabsEl = h('div', { class: 'mtabs' });
      const body = h('div', { class: 'mbody' });
      const s = this.show.settings;
      const changed = () => this.markDirty();
      const pages = {
        outputs: () => {
          body.append(h('p', { class: 'info', style: 'color:var(--dim);margin-top:0' }, 'Each video/image/text cue picks one of these outputs. Fullscreen outputs cover the chosen display (e.g. HDMI projector or second monitor).'));
          body.append(h('div', { class: 'out-row head' }, h('span', {}, 'Name'), h('span', {}, 'Mode'), h('span', {}, 'Display'), h('span'), h('span'), h('span')));
          for (const o of s.outputs) {
            const name = h('input', { type: 'text', value: o.name, onchange: () => { o.name = name.value; changed(); this.outputs.place(o.id); } });
            const mode = h('select', { onchange: () => { o.mode = mode.value; changed(); this.outputs.place(o.id); } },
              h('option', { value: 'window' }, 'Window'), h('option', { value: 'fullscreen' }, 'Fullscreen'));
            mode.value = o.mode;
            const disp = h('select', { onchange: () => { o.displayId = disp.value; changed(); this.outputs.place(o.id); } },
              h('option', { value: '' }, 'Primary display'),
              ...displays.map(d => h('option', { value: d.id }, `${d.index}: ${d.label} — ${d.bounds.width}×${d.bounds.height}${d.primary ? ' (primary)' : ''}`)));
            disp.value = displays.some(d => d.id === o.displayId) ? o.displayId : '';
            body.append(h('div', { class: 'out-row' }, name, mode, disp,
              h('button', { class: 'sbtn', onclick: () => this.outputs.ensure(o.id) }, 'Open'),
              h('button', { class: 'sbtn', onclick: () => this.outputs.close(o.id) }, 'Close'),
              h('button', { class: 'sbtn', disabled: s.outputs.length < 2, onclick: () => {
                s.outputs = s.outputs.filter(x => x !== o); this.outputs.close(o.id); changed(); render('outputs');
              } }, 'Remove')));
            // Second line: background when idle, test pattern, corner pin.
            o.bg = o.bg || { mode: 'black', color: '#000000', file: '', fit: 'contain' };
            const bgMode = h('select', { title: 'What this output shows when no cue is on it', onchange: () => { o.bg.mode = bgMode.value; changed(); this.outputs.applyBg(o.id); render('outputs'); } },
              h('option', { value: 'black' }, 'Black'), h('option', { value: 'color' }, 'Colour'), h('option', { value: 'image' }, 'Image…'));
            bgMode.value = o.bg.mode || 'black';
            const bgCtl = o.bg.mode === 'color'
              ? h('input', { type: 'color', value: o.bg.color || '#000000', oninput: (e) => { o.bg.color = e.target.value; changed(); this.outputs.applyBg(o.id); } })
              : o.bg.mode === 'image'
                ? h('button', { class: 'sbtn', title: o.bg.file || '', onclick: async () => { const f = await sp.pickFile(); if (!f) return; o.bg.file = f; changed(); this.outputs.applyBg(o.id); render('outputs'); } },
                  o.bg.file ? Icon.label('image', o.bg.file.split(/[\\/]/).pop()) : 'Choose image…')
                : null;
            const pat = h('select', { title: 'Test pattern on this output (not saved with the show)', onchange: () => { this.outputs.setPattern(o.id, pat.value); } },
              ...Object.entries(OutputManager.PATTERNS).map(([k, l]) => h('option', { value: k }, l)));
            pat.value = this.outputs.patterns[o.id] || '';
            const res = h('select', { title: 'Size the picture is laid out at; scaled to the display with black bars. Auto = the display size.', onchange: () => { o.res = res.value === 'auto' ? '' : res.value; changed(); this.outputs.applyRes(o.id); this.outputs.applyPin(o.id); } },
              ...Object.entries(OutputManager.RESOLUTIONS).map(([k, l]) => h('option', { value: k }, l)));
            res.value = o.res || 'auto';
            const pinOn = h('input', { type: 'checkbox', title: 'Corner pin / keystone this output' });
            pinOn.checked = !!(o.pin && o.pin.on);
            pinOn.addEventListener('change', () => { o.pin = o.pin || { on: false, pts: [[0, 0], [1, 0], [1, 1], [0, 1]] }; o.pin.on = pinOn.checked; changed(); this.outputs.applyPin(o.id); if (!pinOn.checked) this.outputs.editPin(o.id, false); render('outputs'); });
            const editing = this.outputs.pinEditing === o.id;
            body.append(h('div', { class: 'out-row2' },
              h('span', { class: 'dim' }, 'Background'), bgMode, bgCtl,
              h('span', { class: 'dim' }, 'Resolution'), res,
              h('span', { class: 'dim' }, 'Test pattern'), pat,
              h('label', { class: 'inl', title: 'Off = no warping and no extra work' }, pinOn, ' Corner pin'),
              h('button', { class: 'sbtn' + (editing ? ' on' : ''), disabled: !pinOn.checked, onclick: () => { this.outputs.editPin(o.id, !editing); render('outputs'); } }, editing ? Icon.label('check', 'Done') : Icon.label('target', 'Edit corners')),
              h('button', { class: 'sbtn', disabled: !pinOn.checked, onclick: () => { this.outputs.resetPin(o.id); } }, 'Reset pin')));
          }
          body.append(h('div', { style: 'display:flex;gap:8px;margin-top:12px' },
            h('button', { class: 'sbtn', onclick: () => { const n = s.outputs.length + 1; s.outputs.push({ id: 'out' + Date.now().toString(36), name: `Output ${n}`, mode: 'window', displayId: '' }); changed(); render('outputs'); } }, '+ Add output'),
            h('button', { class: 'sbtn', onclick: () => this.outputs.identify() }, 'Identify outputs'),
            h('span', { style: 'color:var(--dim);align-self:center' }, `${displays.length} display(s) connected`)));
        },
        audio: () => {
          const sel = h('select', { onchange: () => { s.defaultDevice = sel.value; changed(); } },
            h('option', { value: '' }, 'System default'),
            ...this.audioDevices.filter(d => d.deviceId !== 'default').map(d => h('option', { value: d.deviceId }, d.label || 'Audio device')));
          sel.value = s.defaultDevice || '';
          body.append(
            h('div', { class: 'fld' }, h('label', {}, 'Show default device'), h('div', { class: 'ctl' }, sel,
              h('button', { class: 'btn sbtn', onclick: () => this.testTone(sel.value) }, 'Test tone'))),
            h('p', { style: 'color:var(--dim);margin:4px 0 10px' }, 'Each cue can override this in Audio › Device. Select several cues (or a group) to assign them all at once.'));
          // VST3
          const vs = this.vst.status;
          const buf = h('select', { onchange: () => { s.vstBuffer = parseInt(buf.value, 10); changed(); } },
            ...[[1024, '1024 samples (≈ 27 ms, may crackle under load)'], [2048, '2048 samples (≈ 48 ms, recommended)'], [4096, '4096 samples (≈ 91 ms, safest)']]
              .map(([v, l]) => h('option', { value: String(v) }, l)));
          buf.value = String(s.vstBuffer || 2048);
          const folderList = h('div', { class: 'vst-folders' });
          const drawFolders = () => {
            folderList.innerHTML = '';
            folderList.append(h('div', { class: 'vf' }, h('span', {}, 'C:\\Program Files\\Common Files\\VST3'), h('span', { class: 'dim' }, 'standard')));
            for (const f of vs.userFolders || []) folderList.append(h('div', { class: 'vf' }, h('span', {}, f),
              h('button', { class: 'btn', onclick: async () => { vs.userFolders = vs.userFolders.filter(x => x !== f); await sp.vstSetFolders(vs.userFolders); drawFolders(); } }, 'Remove')));
          };
          drawFolders();
          const rate = h('select', { onchange: () => { s.sampleRate = parseInt(rate.value, 10); changed(); this.toast('Sample rate applies to cues started from now on'); } },
            ...[44100, 48000, 96000].map(r => h('option', { value: String(r) }, `${r / 1000} kHz`)));
          rate.value = String(s.sampleRate || 48000);
          const ac = h('input', { type: 'checkbox' }); ac.checked = s.autoConvert !== false;
          ac.addEventListener('change', () => { s.autoConvert = ac.checked; changed(); });
          body.append(
            h('div', { class: 'fld' }, h('label', {}, 'Show sample rate'), h('div', { class: 'ctl' }, rate,
              h('span', { class: 'unit' }, 'every cue is mixed at this rate; Media Tools can also convert files to it'))),
            h('div', { class: 'fld' }, h('label', {}, 'Unsupported files'), h('div', { class: 'ctl' }, h('label', { class: 'inl' }, ac, ' Convert automatically on import'),
              h('button', { class: 'btn', onclick: () => { this.closeModal(); this.media.open(); } }, Icon.label('tools', 'Media Tools…')))));
          body.append(h('div', { class: 'ins-sec' }, 'VST3 plug-ins'),
            h('div', { class: 'fld' }, h('label', {}, 'VST buffer'), h('div', { class: 'ctl' }, buf)),
            h('div', { class: 'fld' }, h('label', {}, 'Plug-in folders'), folderList),
            h('div', { style: 'display:flex;gap:8px;margin-top:8px;align-items:center' },
              h('button', { class: 'sbtn', onclick: async () => {
                const f = await sp.pickFolder(); if (!f) return;
                vs.userFolders = [...new Set([...(vs.userFolders || []), f])]; await sp.vstSetFolders(vs.userFolders); drawFolders();
              } }, '+ Add folder'),
              h('button', { class: 'sbtn', disabled: !vs.available, onclick: async () => { await this.vst.rescan(); this.openSettings('audio'); } }, Icon.label('refresh', 'Rescan plug-ins')),
              h('span', { class: 'dim' }, vs.available ? `${this.vst.plugins.length} effect(s) found` : vs.reason)));
        },
        osc: () => {
          const o = { ...prefs.osc };
          const en = h('input', { type: 'checkbox' }); en.checked = o.enabled;
          const port = h('input', { type: 'number', class: 'num', value: o.port, min: 1024, max: 65535 });
          const bind = h('input', { type: 'text', value: o.bindAddress || '0.0.0.0', placeholder: '0.0.0.0' });
          const allow = h('input', { type: 'text', value: (o.allow || []).join(', '), placeholder: 'empty = anyone, e.g. 192.168.1.20' });
          const fh = h('input', { type: 'text', value: o.feedbackHost, placeholder: 'e.g. 127.0.0.1 (Companion PC)' });
          const fp = h('input', { type: 'number', class: 'num', value: o.feedbackPort, min: 1, max: 65535 });
          const aw = h('input', { type: 'checkbox' }); aw.checked = o.allowWrite === true;
          const sc = h('input', { type: 'checkbox' }); sp.scriptGet().then(v => { sc.checked = v.enabled; }).catch(() => {});
          const np = h('input', { type: 'checkbox' }); sp.netGet().then(v => { np.checked = v.allowPublic; }).catch(() => {});
          const f = (l, c) => h('div', { class: 'fld' }, h('label', {}, l), h('div', { class: 'ctl' }, c));
          body.append(
            f('Enable OSC', en), f('Listen on UDP port', port),
            f('Listen on', bind), h('div', { class: 'dim' }, '127.0.0.1 = this PC only'),
            f('Let OSC change cues', aw), h('div', { class: 'dim' }, 'Off = OSC can only start, stop and read cues. On = it can also rename, renumber, re-colour, arm and change waits. Keep the allowed senders list short when this is on.'),
            f('Allowed senders', allow), h('div', { class: 'dim' }, 'Comma-separated IPs; empty = anyone. Companion\'s IP must be listed here if you list any.'),
            h('div', { class: 'ins-sec', style: 'margin-top:12px' }, 'Network cues'),
            f('Allow other hosts', np), h('div', { class: 'dim' }, 'Off = Network cues can only reach this PC and the local network (10.x, 172.16-31.x, 192.168.x). On = any host.'),
            h('div', { class: 'ins-sec', style: 'margin-top:12px' }, 'Script cues'),
            f('Run script cues', sc), h('div', { class: 'dim' }, 'Off = Script cues do nothing. On = they run their JavaScript in an isolated worker that can only start, stop, arm and disarm cues, for at most 1 second. Only turn this on for shows you trust.'),
            h('div', { class: 'ins-sec', style: 'margin-top:12px' }, 'Feedback (optional)'),
            f('Send status to host', fh), f('Feedback port', fp),
            h('div', { style: 'margin-top:12px;display:flex;gap:8px;align-items:center' },
              h('button', { class: 'pbtn', onclick: async () => {
                const al = allow.value.split(/[\s,;]+/).filter(Boolean);
                const cfg = { allowWrite: aw.checked, enabled: en.checked, port: parseInt(port.value, 10) || 53100, bindAddress: bind.value.trim() || '0.0.0.0', allow: al, feedbackHost: fh.value.trim(), feedbackPort: parseInt(fp.value, 10) || 53101 };
                await sp.netSet({ allowPublic: np.checked });
                await sp.scriptSet({ enabled: sc.checked });
                await sp.setOsc(cfg); Object.assign(prefs.osc, cfg); this.renderOscBadge();
                this.toast('OSC settings applied', 'ok');
              } }, 'Apply'),
              h('span', { style: 'color:var(--dim)' }, 'In Companion add a "Generic: OSC" connection pointing at this PC\'s IP and port. See Help for addresses.')));
        },
        midi: async () => {
          if (!this.link) { body.append(h('div', { class: 'dim' }, 'MIDI input needs the split playback window (not available with --sp-single).')); return; }
          const cfg = await sp.midiGet();
          const on = h('input', { type: 'checkbox' }); on.checked = cfg.enabled;
          const lc = h('select', {}, h('option', { value: 'any' }, 'Any'), ...Array.from({ length: 16 }, (_, i) => h('option', { value: String(i + 1) }, String(i + 1)))); lc.value = String(cfg.listenChannel);
          const mscOn = h('input', { type: 'checkbox' }); mscOn.checked = cfg.msc.enabled;
          const dev = h('input', { type: 'text', class: 'num', value: cfg.msc.device, placeholder: 'all' });
          const f = (l, c) => h('div', { class: 'fld' }, h('label', {}, l), h('div', { class: 'ctl' }, c));
          const rows = cfg.mappings.map(m => ({ ...m })), list = h('div', {});
          const CMDS = ['go', 'stop', 'panic', 'hardstop', 'pause', 'resume', 'togglepause', 'next', 'prev', 'reset'], KINDS = { noteon: 'Note On', noteoff: 'Note Off', cc: 'Control Change', pc: 'Program Change' };
          const draw = () => {
            list.replaceChildren(...rows.map((m, i) => {
              const cmd = h('select', { onchange: () => { m.command = cmd.value; } }, ...CMDS.map(c => h('option', { value: c }, c))); cmd.value = m.command;
              const kind = h('select', { onchange: () => { m.kind = kind.value; } }, ...Object.entries(KINDS).map(([k, l]) => h('option', { value: k }, l))); kind.value = m.kind;
              const ch = h('input', { type: 'text', class: 'num', value: m.channel === undefined ? '' : m.channel, placeholder: 'ch', onchange: () => { if (ch.value === '') delete m.channel; else m.channel = ch.value; } });
              const b1 = h('input', { type: 'text', class: 'num', value: m.b1, onchange: () => { m.b1 = b1.value; } }), b2 = h('input', { type: 'text', class: 'num', value: m.b2, onchange: () => { m.b2 = b2.value; } });
              const cap = h('button', { class: 'btn', onclick: () => { cap.textContent = 'Waiting…'; this.onMidiCaptured = (d) => { Object.assign(m, { kind: d.kind, channel: d.channel, b1: String(d.b1), b2: d.kind === 'pc' ? 'any' : String(d.b2) }); this.onMidiCaptured = null; draw(); }; this.pb('midiCapture', { on: true }); } }, 'Capture');
              return h('div', { style: 'display:flex;gap:6px;margin:4px 0;align-items:center' }, cmd, kind, ch, b1, b2, cap, h('button', { class: 'btn', onclick: () => { rows.splice(i, 1); draw(); } }, 'Remove'));
            }));
          };
          draw();
          const ports = (this.midiPorts && this.midiPorts.names) || [];
          body.append(f('Enable MIDI input', on), f('Listen on channel', lc),
            h('div', { class: 'dim' }, ports.length ? `Input ports: ${ports.join(', ')}` : 'No MIDI input ports found (after enabling, plug a device in or start a virtual port).'),
            h('div', { class: 'ins-sec', style: 'margin-top:12px' }, 'Show control (MSC)'), f('Accept MSC', mscOn), f('Device id', dev),
            h('div', { class: 'ins-sec', style: 'margin-top:12px' }, 'Controls'), h('div', { class: 'dim' }, 'Command · message · channel (empty = the listen channel) · byte 1 · byte 2 (a number, >n, <n or any)'), list,
            h('div', { style: 'display:flex;gap:8px;margin-top:8px' },
              h('button', { class: 'btn', onclick: () => { rows.push({ command: 'go', kind: 'noteon', b1: 'any', b2: '>0' }); draw(); } }, '+ Add control'),
              h('button', { class: 'pbtn', onclick: async () => {
                await sp.midiSet({ enabled: on.checked, listenChannel: lc.value, mappings: rows, msc: { enabled: mscOn.checked, device: dev.value.trim() || 'all' } });
                this.toast('MIDI settings applied', 'ok');
              } }, 'Apply')));
        },
        general: () => {
          const f = (l, c, hint) => h('div', { class: 'fld' }, h('label', {}, l), h('div', { class: 'ctl' }, c, hint ? h('span', { class: 'unit' }, hint) : null));
          const name = h('input', { type: 'text', value: this.show.name, onchange: () => { this.show.name = name.value; changed(); this.updateTitle(); } });
          const pt = h('input', { type: 'number', class: 'num', value: s.panicTime, step: 0.1, min: 0, onchange: () => { s.panicTime = parseFloat(pt.value) || 0; changed(); this.renderEscMode(); } });
          const em = h('select', { onchange: () => { this.setEscMode(em.value, true); changed(); } }, h('option', { value: 'fade' }, 'Fade out (press twice to cut)'), h('option', { value: 'cut' }, 'Cut (stop everything at once)'));
          em.value = s.escMode === 'cut' ? 'cut' : 'fade';
          const gl = h('input', { type: 'number', class: 'num', value: s.goLockout, step: 0.05, min: 0, onchange: () => { s.goLockout = parseFloat(gl.value) || 0; changed(); } });
          const wa = h('input', { type: 'number', class: 'num', value: s.warnAt, step: 1, min: 0, onchange: () => { s.warnAt = parseFloat(wa.value) || 0; changed(); } });
          const chk = (key, def = true) => { const i = h('input', { type: 'checkbox' }); i.checked = s[key] !== undefined ? s[key] !== false : def; i.addEventListener('change', () => { s[key] = i.checked; changed(); }); return i; };
          body.append(f('Show name', name), f('Esc / PANIC', em, 'also the FADE / CUT button next to PANIC'), f('Panic fade time', pt, 'seconds, when Esc / PANIC is set to Fade out'),
            f('Double-GO protection', gl, 'seconds'), f('Countdown warning at', wa, 'seconds remaining'),
            h('div', { class: 'ins-sec', style: 'margin-top:10px' }, 'Playback'),
            f('Preload standby video', chk('preloadVideo'), 'the next video waits paused on its output (if it is open) → instant start'),
            f('Seamless video loops', chk('seamlessLoops'), 'looping video uses two players that take turns → no gap at the loop point'),
            f('Keep display awake', chk('preventSleep'), 'no sleep / screensaver on the Show page or while cues play'),
            f('Offer pre-show check', chk('preshowPrompt'), 'when you go to the SHOW page (never required)'),
            h('div', { class: 'ins-sec', style: 'margin-top:10px' }, 'Logs & feedback'),
            f('Logs', h('span', { class: 'mt-act' },
              h('button', { class: 'btn', onclick: () => sp.logsOpen('dir') }, 'Open logs folder'),
              h('button', { class: 'btn', onclick: () => sp.logsOpen('file') }, 'Open current log'),
              h('button', { class: 'btn', onclick: async () => { const r = await sp.logsReport(); if (r) this.toast('Feedback report saved: ' + r.split(/[\\/]/).pop(), 'ok'); } }, 'Create feedback report…')),
              'also in Show › Logs and Help › Logs'));
        },
      };
      const render = (t) => {
        tab = t; body.innerHTML = ''; tabsEl.innerHTML = '';
        for (const [k, label] of [['outputs', 'Video Outputs'], ['audio', 'Audio'], ['osc', 'OSC / Companion'], ['midi', 'MIDI'], ['general', 'General']]) {
          tabsEl.append(h('button', { class: k === tab ? 'active' : '', onclick: () => render(k) }, label));
        }
        pages[tab]();
      };
      render(tab);
      this.openModal('Settings', body, tabsEl);
    }

    testTone(deviceId) {
      const ctx = getAudioContext(window, deviceId);
      ctx.resume();
      const o = ctx.createOscillator(), g = ctx.createGain();
      o.frequency.value = 1000; g.gain.value = 0.1;
      o.connect(g); g.connect(ctx.destination);
      o.start(); o.stop(ctx.currentTime + 1);
    }

    openHelp() {
      const rows = (list) => h('table', { class: 'help-table' }, ...list.map(([a, b]) => h('tr', {}, h('td', {}, a), h('td', {}, b))));
      const all = h('div', {},
        h('h3', {}, 'Pages'),
        rows([['EDIT page (Ctrl+1)', 'Build the show: cue list or cart plus the inspector. Clicking a cart square selects it for editing.'],
          ['SHOW page (Ctrl+2)', 'Run the show: big transport, cue list or cart, nothing editable. Clicking a cart square plays it.']]),
        h('h3', {}, 'Keyboard'),
        rows([['Space', 'GO — fire the standby cue and move to the next'], ['Esc', 'Panic — fade everything out (press again for hard stop)'],
          ['P', 'Pause / resume everything'], ['↑ / ↓', 'Move the playhead'], ['← / →', 'Collapse / expand group'],
          ['Double-click', 'Fire that cue now'], ['Del', 'Delete selected cues'], ['Ctrl+Z / Ctrl+Y', 'Undo / redo'],
          ['Ctrl+C / X / V', 'Copy / cut / paste cues'], ['Ctrl+D', 'Duplicate'], ['Ctrl+G / Ctrl+Shift+G', 'Group / ungroup'],
          ['Ctrl+S / Ctrl+O', 'Save / open show'], ['Ctrl+I', 'Add media files'], ['Ctrl+,', 'Settings']]),
        h('h3', {}, `OSC commands (UDP port ${this.oscStatus.port || 53100})`),
        h('p', {}, 'All addresses may optionally be prefixed with /showplayer. Feedback is still sent on /showplayer/… so existing Companion setups keep working. Cue numbers can be sent in the address or as the first argument.'),
        rows([['/go', 'GO'], ['/go <number>', 'Jump playhead to cue and GO'], ['/stop', 'Stop all'], ['/panic', 'Panic fade (twice = hard stop)'],
          ['/hardstop', 'Stop everything immediately'], ['/pause  /resume  /togglepause', 'Pause / resume everything'],
          ['/next  /prev', 'Move playhead down / up'], ['/select <number>', 'Put playhead on cue'],
          ['/cue/<number>/start', 'Fire a cue directly (also /cue/<n>/go)'], ['/cue/<number>/stop', 'Stop a cue'],
          ['/cue/<number>/pause', 'Toggle pause on a cue'], ['/cue/<number>/devamp', 'Leave the loop at the end of the current pass'],
          ['/cue/<number>/select', 'Put playhead on cue'], ['/cue/start <number>', 'Same as /cue/<number>/start'],
          ['/cue/<number>/timer/add <seconds>', 'Timer cue: add time (negative = take time off), live while it runs'], ['/cue/<number>/timer/restart', 'Timer cue: start counting again from the top']]),
        h('h3', {}, 'OSC feedback (sent to the feedback host/port)'),
        rows([['/showplayer/playhead/number, /name', 'Standby cue'], ['/showplayer/active/name, /number', 'Most recent running cue'],
          ['/showplayer/active/elapsed, /remaining', 'Time as mm:ss'], ['/showplayer/active/count', 'Number of running cues'], ['/showplayer/state', 'idle / playing / paused']]),
        h('h3', {}, 'Waveform editor (Time & Loops, Audio)'),
        rows([['Drag green I / red O handles', 'Set in and out points'], ['Drag yellow squares', 'Set fade-in / fade-out length'],
          ['Click / drag in the waveform', 'Place the cursor; scrubs while the cue plays'], ['Mouse wheel', 'Zoom around the mouse (Shift+wheel or drag the ruler to scroll)'],
          ['Double-click / F', 'Show whole file'], ['I / O (waveform focused)', 'Set in / out at the play position or cursor'], ['Preview', 'Play from the cursor without auto-continuing'],
          ['Gain (purple line)', 'Click adds a gain point, drag moves it; right-click, Alt-click, double-click or Delete removes it. Tick “Gain auto” to make the volume follow it']]),
        h('h3', {}, 'Carts'),
        rows([['Lists & Carts sidebar', 'Switch between the cue list and cart pages; + New cart adds a page'],
          ['EDIT page: click a square', 'Select it: inspector shows Square (cue, label, colour, click behaviour) and Cart Settings (grid, feedback colours)'],
          ['EDIT page: drag', 'Cues from the sidebar or media files onto squares; squares onto squares to move them'],
          ['SHOW page / pop-out: click', 'Play the square (start / stop, restart, or start / pause — per square)'],
          ['Space / arrows (cart)', 'Space plays / stops / pauses the SELECTED square only; arrows move the selection'],
          ['MULTIPLAY (per cart)', 'Off (default): starting a square stops this cart\'s other cues. On: squares play together'],
          ['MULTIPLAY (cue list, Show page)', 'On (default): list cues play together. Off: GO stops the other cues started from the list'],
          ['LOOP ALL (per cart)', 'Off (default). On: this cart\'s audio/video cues loop; off again: back to each cue\'s own play count'],
          ['Right-click a cart', 'Rename or delete it (sidebar or cart tab)'],
          ['Cue finished / Esc', 'The next cue (or next square) becomes the standby, ready for Space'],
          ['EDIT page: Ctrl / Shift-click', 'Select several squares (or cues in the library) and edit them together'],
          ['Drag a selected square (or Shift+drag)', 'With several squares selected, drag any of them to move the whole selection; a plain click (no drag) selects just that one'],
          ['Ctrl+C / Ctrl+V (cart)', 'Copy the selected square(s), select the destination square, paste — each paste is an independent copy of the cue'],
          ['Too many cues for the grid', 'Dropping / pasting more cues than fit grows the cart, as square as possible (4×4 → 4×5 → 5×5 …)'],
          ['EDIT FOLLOWS SHOW', 'On: the cue being edited follows the square clicked on the Show page / pop-out'],
          ['Scrub strip (bottom)', 'Waveform of the selected cue: click / drag to jog the cue there; Last 30 s / Last 10 s; drag the centre tab to resize'],
          ['Reset Cues (Ctrl+R)', 'Played cues turn grey; Reset restores their colours'],
          ['Feedback presets', 'On-air: red = playing, green = standby or preview. Pick another preset or set your own colours'],
          ['Pop out', 'Open the cart in its own window with GO / Pause / Stop / Panic']]),
        h('h3', {}, 'Audio effects & VST3'),
        rows([['Knobs', 'Drag up/down (Shift = fine), mouse wheel, double-click = default, click the value to type'],
          ['Power buttons', 'Turn a section (high-pass, low-pass, EQ, compressor) on or off'],
          ['Vocal denoise', 'One knob: removes steady background noise behind voices (≈13 dB at 60 %, ≈20 dB at 100 %)'],
          ['Media Tools (Ctrl+M)', 'Check formats, convert unsupported files, conform every file to the show sample rate'],
          ['VST3 Plugins tab', 'Stereo insert chain per cue, after the built-in effects: add, reorder, Edit opens the plug-in window'],
          ['Compressor › Sidechain', 'Pick another cue as the key: the sound of that cue (after its fader) drives this compressor — e.g. a voice ducking music'],
          ['Bypass / Bypass chain', 'Bypass one plug-in or the whole chain instantly (latency stays the same, so no jump)'],
          ['Settings › Audio', 'Plug-in folders, rescan, and the VST buffer (latency vs. safety)']]),
        h('h3', {}, 'Video & outputs'),
        rows([['B / Video Black', 'Fade every video output to black (audio keeps playing); again to restore. OSC /blackout [0|1]'],
          ['Standby preload', 'The next video waits paused on its open output, so GO starts instantly (Settings › General)'],
          ['Seamless loops', 'Looping video uses two players that take turns — no gap at the loop point'],
          ['Layer · Blend mode', 'Higher layers are on top; Screen / Add for light effects, Multiply for shadows (Display & Geometry)'],
          ['Replace layer', 'Starting the cue fades out whatever else is on that output + layer, over its fade-in'],
          ['Settings › Video Outputs', 'Per output: background when idle (black, colour, image), test pattern, corner pin'],
          ['Corner pin', 'Tick Corner pin, then Edit corners: drag the 4 yellow handles on the output; arrows nudge (Shift ×10). Off = no warping cost'],
          ['Show › Test Pattern', 'Bars, grid, ramp, solid colours or name & resolution on every output (OSC /pattern bars|grid|off)'],
          ['◀| |▶  ( , . ← → )', 'Frame step on the scrub strip / waveform (video); in and out points snap to frames'],
          ['Text & Style tab', 'Fonts, outline, shadow, box, templates; live clock / countdown / count-up — {t} in the text places the time'],
          ['Timer cue', 'Count down from a time, down to a time of day, or up; format, warning / critical colours, flash, progress bar, what happens at zero; ±10 s / ±1 min live'],
          ['Media Tools', 'Transparent files: Keep (WebM VP9 alpha) or Flatten; interlaced → deinterlaced, HDR → SDR, variable → constant frame rate'],
          ['Show › Pre-show Check', 'Offered on the way to the SHOW page (never required): media, formats, outputs, devices, plug-ins + playback test'],
          ['File › Relink Missing Media', 'Pick a folder: every missing file is found by name (sub-folders too)'],
          ['File › Collect and Package', 'Copies the show and all its media into one folder that opens on any computer'],
          ['Ctrl+Z / Ctrl+Y', 'Undo / redo every edit, inspector changes included (the toast says what was undone)']]),
        h('h3', {}, 'Cue sequencing'),
        h('p', {}, 'Auto-continue fires the next cue after this cue\'s pre-wait + post-wait. Auto-follow fires the next cue when this cue finishes. Groups either start all children together or play them as a sequence that follows each child\'s continue mode.'));
      // Split the reference into tabs so each page fits without scrolling.
      const sections = []; let cur = null;
      for (const el of [...all.children]) {
        if (el.tagName === 'H3') { cur = { title: el.textContent, els: [] }; sections.push(cur); } else if (cur) cur.els.push(el);
      }
      const groups = [['Basics', ['Pages', 'Keyboard', 'Cue sequencing']], ['OSC', sections.filter(s => s.title.startsWith('OSC')).map(s => s.title)],
        ['Waveform', [sections.find(s => s.title.startsWith('Waveform')).title]], ['Carts', ['Carts']], ['Audio & VST', ['Audio effects & VST3']], ['Video & outputs', ['Video & outputs']]];
      const tabsEl = h('div', { class: 'mtabs' });
      const body = h('div', { class: 'mbody help' });
      const show = (gi) => {
        tabsEl.innerHTML = ''; body.innerHTML = '';
        groups.forEach(([label], i) => tabsEl.append(h('button', { class: i === gi ? 'active' : '', onclick: () => show(i) }, label)));
        for (const t of groups[gi][1]) { const s = sections.find(x => x.title === t); if (s) body.append(h('h3', {}, s.title), ...s.els); }
      };
      show(0);
      this.openModal('Help', body, tabsEl);
    }
  }

  window.App = App;
  window.app = new App();
})();
