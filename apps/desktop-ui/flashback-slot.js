// <flashback-slot>: the place on the Media Server page where Flashback shows.
// StageBay rebuilds its pages when a project opens or the language changes, and a removed iframe stops
// everything it plays. So there is ONE iframe, on the body, that is never removed: it is laid over the slot
// while the page shows and only made invisible (still running) otherwise.
(function () {
  'use strict';
  let frame = null, slot = null, watch = null;
  function start() {
    frame = document.createElement('iframe');
    frame.id = 'flashback-frame';
    frame.title = 'Flashback Player';
    frame.allow = 'autoplay; fullscreen; microphone; speaker-selection; midi; display-capture; clipboard-read; clipboard-write';
    frame.src = window.__TAURI_INTERNALS__.convertFileSrc('', 'flashback');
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
      if (!frame) start();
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
})();
