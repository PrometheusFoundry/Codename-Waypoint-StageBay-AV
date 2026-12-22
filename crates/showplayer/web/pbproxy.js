// UI side of the process split (step 3 of docs/process-split.md): the MessagePort link to the playback window
// (src/playback.js) and the stand-in for app.outputs. Only used when main loaded this page with ?sp=split.
//   UI -> playback  {type:'cmd', epoch, seq, op, args}       every app.pb(op, args), in order
//   playback -> UI  {type:'state', epoch, ack, changed, snap}   engine.state(), ~30 Hz and on change
//                   {type:'ev', epoch, kind, ...}               toast, banner, played, playhead, cartSelect, ...
//                   {type:'hello', epoch, hasShow, show, playhead, runs}   the reply to our hello on every (re)link
// main rebuilds the pair on every UI reload (new epoch); messages of another epoch are ignored on both sides.
(function () {
  // Show-document ops that must not be replayed over a replica we just adopted from the playback window.
  const DOC_OPS = new Set(['show:replace', 'show:meta', 'show:patch', 'modes', 'loopAll', 'cartViews', 'missing', 'mediaInfo', 'preloadLoops']);

  class PbLink {
    constructor(app) {
      this.app = app; this.q = []; this.port = null; this.epoch = 0; this.seq = 0; this.ready = false; this.phSeq = 0;
      window.addEventListener('message', (e) => { if (e.source !== window) return; const i = e.data && e.data.spPbPort; if (i && e.ports[0]) this.link(e.ports[0], i.epoch); });
    }
    link(port, epoch) {
      if (this.port) try { this.port.close(); } catch {}
      this.port = port; this.epoch = epoch; this.ready = false; this.helloed = false;
      port.onmessage = (m) => this.onMsg(m.data);
      this.post('hello');
      clearTimeout(this.helloT); this.helloT = setTimeout(() => { if (!this.ready) this.open(false); }, 3000); // playback not answering: send what we have
    }
    post(op, args = {}) { const seq = ++this.seq; this.port.postMessage({ type: 'cmd', epoch: this.epoch, seq, op, args }); return seq; }
    // Commands wait here until the hello round trip is done (the replica may be adopted first).
    send(op, args = {}) {
      if (this.port && this.ready) return this.post(op, args);
      this.q.push([op, args]); if (this.q.length > 500) { this.q.shift(); console.warn('pb link: command queue full, oldest dropped'); }
    }
    open(adopted) {
      clearTimeout(this.helloT); this.ready = true;
      for (const [op, args] of this.q.splice(0)) if (!(adopted && DOC_OPS.has(op))) this.post(op, args);
      this.app.maybeStartup();
    }
    onMsg(d) {
      if (!d || d.epoch !== this.epoch) return;
      if (d.type === 'hello') { if (this.helloed) return; this.helloed = true; const adopted = this.app.onHello(d); if (!this.ready) this.open(adopted); } // (a late hello still syncs: the timeout only flushed the queue)
      else if (d.type === 'state') this.app.onState(d);
      else if (d.type === 'ev') this.app.onPbEvent(d);
    }
  }

  // app.outputs in split mode: reads come from the latest snapshot, calls become 'out' commands for the playback window's
  // OutputManager (which owns the output windows). The show settings it reads (names, modes, pin, bg) are synced first.
  class OutputProxy {
    constructor(app) { this.app = app; }
    get st() { return this.app.snap.outputs; }
    get black() { return this.st.black; }
    get patterns() { return this.st.patterns || {}; }
    get pinEditing() { return this.st.pin; }
    isOpen(id) { return this.st.open.includes(id); }
    anyPattern() { return Object.keys(this.patterns).length > 0; }
  }
  for (const m of ['ensure', 'place', 'openAll', 'closeAll', 'close', 'identify', 'applyBg', 'setBlack', 'setPattern', 'setPatternAll', 'applyPin', 'editPin', 'resetPin']) {
    OutputProxy.prototype[m] = function (...a) { this.app.syncMeta(); this.app.pb('out', { m, a }); };
  }

  window.PbLink = PbLink; window.OutputProxy = OutputProxy;
})();
