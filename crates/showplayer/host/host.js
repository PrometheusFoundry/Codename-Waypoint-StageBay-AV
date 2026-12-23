// The frame around StageBay Media Server's operator page: its zoom, and files dropped on it. The playback page is not in here but
// next to this one, in a process of its own (media-server-slot.js).
(function () {
  'use strict';
  const ui = document.getElementById('ui');

  // StageBay Media Server's window was never narrower than 1000, and its header needs about 1280: in a narrower place the page is drawn smaller, not cut off.
  const MIN = 1280;
  let zoom = 1;
  function fit() {
    const z = zoom * Math.min(1, innerWidth / MIN);
    Object.assign(ui.style, { width: `${innerWidth / z}px`, height: `${innerHeight / z}px`, transform: z === 1 ? '' : `scale(${z})` });
  }
  window.stagebayZoom = (cmd) => {
    zoom = cmd === 'zoom-reset' ? 1 : Math.max(0.5, Math.min(2, zoom + (cmd === 'zoom-in' ? 0.1 : -0.1)));
    fit();
  };
  // Only WebView2 can tell StageBay where dropped files are (player/win.rs). This page asks, not StageBay's own: files
  // that went through another process make the browser end the whole window.
  window.stagebayDrop = (id, files) => {
    const w = window.chrome && window.chrome.webview;
    if (w && w.postMessageWithAdditionalObjects) w.postMessageWithAdditionalObjects(`stagebay-media-drop:${id}`, files);
  };
  window.addEventListener('resize', fit);
  fit();
  window.addEventListener('focus', () => ui.contentWindow.focus());
  window.addEventListener('message', (e) => { if (e.data === 'stagebay:focus') ui.contentWindow.focus(); });
})();
