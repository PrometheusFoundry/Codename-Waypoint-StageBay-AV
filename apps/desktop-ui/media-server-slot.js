// <stagebay-media-slot>: the place on the Media Server page where StageBay Media Server shows.
// StageBay rebuilds its pages when a project opens or the language changes, and a removed iframe stops
// everything it plays. So there is ONE iframe, on the body, that is never removed: it is laid over the slot
// while the page shows and only made invisible (still running) otherwise.
// Beside it runs the playback page, at an address of its own: the browser then gives it its own process, as StageBay Media Server
// did, so a busy or crashed operator screen never stops a running cue. This file links the two.
(function () {
  'use strict';
  let frame = null, engine = null, slot = null, watch = null, epoch = 0, ready = false, late = 0, flushing = 0, linked = false;
  const queued = []; // messages from the Cues page that came before the player was up
  const pages = { ui: null, pb: null };
  const at = (scheme) => window.__TAURI_INTERNALS__.convertFileSrc('', scheme);
  function startEngine() {
    if (engine) engine.remove();
    pages.pb = null;
    engine = document.createElement('iframe');
    engine.id = 'stagebay-media-engine';
    engine.title = 'StageBay Media Server playback';
    engine.tabIndex = -1;
    engine.allow = 'autoplay; microphone; speaker-selection; midi';
    engine.src = `${at('stagebay-media-engine')}playback.html`;
    // Tiny, but in view and not hidden: the browser slows down a page it thinks nobody sees.
    Object.assign(engine.style, { position: 'fixed', left: '0', bottom: '0', width: '1px', height: '1px', border: '0', opacity: '0', pointerEvents: 'none' });
    document.body.appendChild(engine);
  }
  // The player's video outputs, as its playback page reports them (cue-link.js): the cue inspector picks from them.
  window.stagebayOutputs = [];
  // The size of each picture the inspector asked about (cue-link.js 'probe'): file -> { width, height }, 0 when unknown.
  window.stagebayMediaInfo = {};
  window.addEventListener('message', (e) => {
    const list = e.data && e.data.stagebayOutputs;
    if (Array.isArray(list) && engine && e.source === engine.contentWindow) window.stagebayOutputs = list;
    const info = e.data && e.data.stagebayMediaInfo;
    if (info && typeof info.file === 'string' && engine && e.source === engine.contentWindow) {
      window.stagebayMediaInfo[info.file] = { width: Number(info.width) || 0, height: Number(info.height) || 0, tracks: Array.isArray(info.tracks) ? info.tracks.map(String) : [] };
      window.dispatchEvent(new CustomEvent('stagebay-media-info'));
    }
    // A line from the player about a cue it started (a sound-track copy being made, or why it plays track 1).
    const note = e.data && e.data.stagebayMediaNote;
    if (note && typeof note.text === 'string' && engine && e.source === engine.contentWindow) {
      window.stagebayMediaNote = note.text;
      window.dispatchEvent(new CustomEvent('stagebay-media-note'));
    }
  });
  // One pair of ports for each load of either page, tagged with an epoch, as main.js did.
  window.addEventListener('message', (e) => {
    const role = e.data && e.data.stagebayLoaded;
    if (role === 'pb' ? !engine || e.source !== engine.contentWindow : role !== 'ui' || !frame || e.source !== frame.contentWindow.frames[0]) return;
    pages[role] = e.source;
    linked = false; // a page that loads again links up again before it takes cues
    if (role === 'ui') show();
    if (!pages.ui || !pages.pb) return;
    const { port1, port2 } = new MessageChannel(), info = { stagebayPort: { epoch: ++epoch } };
    pages.ui.postMessage(info, '*', [port1]);
    pages.pb.postMessage(info, '*', [port2]);
    // The player is up: what the Cues page sent meanwhile goes in, once the two pages have linked up.
    clearTimeout(flushing); flushing = setTimeout(flush, 600);
  });
  function flush() {
    flushing = 0;
    if (!pages.pb || !pages.ui) return;
    linked = true;
    while (queued.length) engine.contentWindow.postMessage({ stagebayMedia: queued.shift() }, '*');
  }
  // The Cues page starts and stops media cues here. The player starts by itself when a cue needs it, behind the
  // page that shows (no need to open the Media Server page first); the messages wait until it is up. False only when
  // there is no player to start (no desktop shell), so the Cues page can say so instead of staying silent.
  window.stagebayMedia = (msg) => {
    if (!frame) {
      if (!window.__TAURI_INTERNALS__) return false;
      // Nothing is running, so a stop, pause, resume or edit has nothing to act on: only a start is kept.
      if (!msg || msg.op !== 'run') return true;
      start(); startEngine();
    }
    if (!linked) {
      if (msg && msg.op === 'stopAll') queued.length = 0;
      else queued.push(msg);
      return true;
    }
    engine.contentWindow.postMessage({ stagebayMedia: msg }, '*');
    return true;
  };
  // A show opened from the file manager (player.rs): its page comes to the front, which also starts the player.
  window.stagebayShowPlayer = () => {
    const tab = document.querySelector('[data-testid=tab-mediaserver]');
    if (tab) tab.click(); else setTimeout(window.stagebayShowPlayer, 200);
  };
  // After a crash of one of them (player.rs).
  window.stagebayPlayerReload = (part) => {
    if (part === 'pb') return startEngine();
    pages.ui = null; frame.remove(); start(); place();
  };
  function start() {
    // After a crash of this whole page the player must come back by itself: outputs are waiting under black covers.
    try { sessionStorage.setItem('stagebay-media', '1'); } catch { /* it then starts with its page */ }
    frame = document.createElement('iframe');
    frame.id = 'stagebay-media-frame';
    frame.title = 'StageBay Media Server';
    frame.allow = 'autoplay; fullscreen; microphone; speaker-selection; midi; display-capture; clipboard-read; clipboard-write';
    frame.src = at('stagebay-media');
    // Below StageBay's own menus, palette and dialogs.
    Object.assign(frame.style, { position: 'fixed', zIndex: '1', border: '0', margin: '0', background: '#090b0e' });
    ready = false;
    clearTimeout(late); late = setTimeout(show, 20000); // a page that never says it is there may show why
    document.body.appendChild(frame);
  }
  // The player's page takes a moment to load, and is only black until then: the slot says so in its place.
  function show() {
    clearTimeout(late);
    ready = true; place();
    if (slot) focus();
  }
  function focus() {
    // Space must be GO as soon as the page shows.
    frame.focus();
    frame.contentWindow.postMessage('stagebay:focus', '*');
  }
  function place() {
    if (slot) slot.note.hidden = ready;
    if (!frame) return;
    const r = slot && slot.getBoundingClientRect();
    const on = ready && !!r && r.width > 0 && r.height > 0;
    // Not display:none: the browser would slow down the fades of a running show.
    frame.style.visibility = on ? 'visible' : 'hidden';
    frame.style.pointerEvents = on ? 'auto' : 'none';
    if (on) Object.assign(frame.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
  }
  customElements.define('stagebay-media-slot', class extends HTMLElement {
    connectedCallback() {
      Object.assign(this.style, { display: 'block', flex: '1 1 0', minHeight: '0', minWidth: '0' });
      // StageBay's own framework keeps nodes of its own in here: they are left alone.
      if (!this.note) this.note = this.appendChild(document.createElement('p'));
      this.note.className = 'muted';
      this.note.textContent = this.dataset.loading || '';
      this.note.style.padding = '12px';
      slot = this;
      if (!frame) { start(); startEngine(); }
      if (watch) watch.disconnect();
      watch = new ResizeObserver(place);
      watch.observe(this); watch.observe(document.body);
      place();
      if (ready) focus();
    }
    disconnectedCallback() {
      if (slot !== this) return;
      slot = null; watch.disconnect(); watch = null;
      place();
      window.focus();
    }
  });
  window.addEventListener('resize', place);
  document.addEventListener('DOMContentLoaded', () => {
    if (window.stagebayOpened) window.stagebayShowPlayer();
    let ran = false;
    try { ran = !!sessionStorage.getItem('stagebay-media'); } catch { /* same */ }
    if (ran && !frame) { start(); startEngine(); place(); }
  });
})();
