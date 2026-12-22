// <flashback-slot>: the place on the Media Server page where Flashback shows.
// StageBay rebuilds its pages when a project opens or the language changes, and a removed iframe stops
// everything it plays. So there is ONE iframe, on the body, that is never removed: it is laid over the slot
// while the page shows and only made invisible (still running) otherwise.
// Beside it runs the playback page, at an address of its own: the browser then gives it its own process, as Flashback
// did, so a busy or crashed operator screen never stops a running cue. This file links the two.
(function () {
  'use strict';
  let frame = null, engine = null, slot = null, watch = null, epoch = 0;
  const pages = { ui: null, pb: null };
  const at = (scheme) => window.__TAURI_INTERNALS__.convertFileSrc('', scheme);
  function startEngine() {
    if (engine) engine.remove();
    pages.pb = null;
    engine = document.createElement('iframe');
    engine.id = 'flashback-engine';
    engine.title = 'StageBay Media Server playback';
    engine.tabIndex = -1;
    engine.allow = 'autoplay; microphone; speaker-selection; midi';
    engine.src = `${at('flashback-engine')}playback.html`;
    // Tiny, but in view and not hidden: the browser slows down a page it thinks nobody sees.
    Object.assign(engine.style, { position: 'fixed', left: '0', bottom: '0', width: '1px', height: '1px', border: '0', opacity: '0', pointerEvents: 'none' });
    document.body.appendChild(engine);
  }
  // One pair of ports for each load of either page, tagged with an epoch, as main.js did.
  window.addEventListener('message', (e) => {
    const role = e.data && e.data.stagebayLoaded;
    if (role === 'pb' ? !engine || e.source !== engine.contentWindow : role !== 'ui' || !frame || e.source !== frame.contentWindow.frames[0]) return;
    pages[role] = e.source;
    if (!pages.ui || !pages.pb) return;
    const { port1, port2 } = new MessageChannel(), info = { stagebayPort: { epoch: ++epoch } };
    pages.ui.postMessage(info, '*', [port1]);
    pages.pb.postMessage(info, '*', [port2]);
  });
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
    try { sessionStorage.setItem('flashback', '1'); } catch { /* it then starts with its page */ }
    frame = document.createElement('iframe');
    frame.id = 'flashback-frame';
    frame.title = 'StageBay Media Server';
    frame.allow = 'autoplay; fullscreen; microphone; speaker-selection; midi; display-capture; clipboard-read; clipboard-write';
    frame.src = at('flashback');
    // Below StageBay's own menus, palette and dialogs.
    Object.assign(frame.style, { position: 'fixed', zIndex: '1', border: '0', margin: '0', background: '#090b0e' });
    document.body.appendChild(frame);
  }
  function place() {
    if (!frame) return;
    const r = slot && slot.getBoundingClientRect();
    const on = !!r && r.width > 0 && r.height > 0;
    // Not display:none: the browser would slow down the fades of a running show.
    frame.style.visibility = on ? 'visible' : 'hidden';
    frame.style.pointerEvents = on ? 'auto' : 'none';
    if (on) Object.assign(frame.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.width}px`, height: `${r.height}px` });
  }
  customElements.define('flashback-slot', class extends HTMLElement {
    connectedCallback() {
      Object.assign(this.style, { display: 'block', flex: '1 1 0', minHeight: '0', minWidth: '0' });
      slot = this;
      if (!frame) { start(); startEngine(); }
      if (watch) watch.disconnect();
      watch = new ResizeObserver(place);
      watch.observe(this); watch.observe(document.body);
      place();
      // Space must be GO as soon as the page shows.
      frame.focus();
      frame.contentWindow.postMessage('stagebay:focus', '*');
    }
    disconnectedCallback() {
      if (slot !== this) return;
      slot = null; watch.disconnect(); watch = null;
      place();
      window.focus();
    }
  });
  // Files dropped on the player: only WebView2 can tell StageBay where they are (player.rs), and only this page can ask.
  window.addEventListener('message', (e) => {
    if (!frame || e.source !== frame.contentWindow || !e.data || !e.data.stagebayDrop) return;
    const w = window.chrome && window.chrome.webview;
    if (w && w.postMessageWithAdditionalObjects) w.postMessageWithAdditionalObjects(`flashback-drop:${e.data.stagebayDrop}`, e.data.files);
  });
  window.addEventListener('resize', place);
  document.addEventListener('DOMContentLoaded', () => {
    if (window.stagebayOpened) window.stagebayShowPlayer();
    let ran = false;
    try { ran = !!sessionStorage.getItem('flashback'); } catch { /* same */ }
    if (ran && !frame) { start(); startEngine(); place(); }
  });
})();
