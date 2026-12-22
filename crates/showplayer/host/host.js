// Links Flashback's operator page and its playback page, the job main.js did with MessageChannelMain:
// one port pair per load of either page, tagged with an epoch.
(function () {
  'use strict';
  const ui = document.getElementById('ui'), pb = document.getElementById('pb');
  const loaded = { ui: false, pb: false };
  let epoch = 0;
  function link() {
    if (!loaded.ui || !loaded.pb) return;
    const { port1, port2 } = new MessageChannel(), info = { epoch: ++epoch };
    // Flashback only accepts a port from its own window, so each page posts it to itself.
    ui.contentWindow.stagebayPort(info, port1);
    pb.contentWindow.stagebayPort(info, port2);
  }
  function ready(name, el) {
    const go = () => { if (el.contentWindow && el.contentWindow.stagebayPort) { loaded[name] = true; link(); } };
    el.addEventListener('load', go);
    try { if (el.contentDocument.readyState === 'complete' && el.contentWindow.location.pathname !== 'blank') go(); } catch {}
  }
  ready('ui', ui); ready('pb', pb);

  // Flashback's window was never narrower than 1000, and its header needs about 1280: in a narrower place the page is drawn smaller, not cut off.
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
  window.stagebayDrop = (id, files) => window.top.postMessage({ stagebayDrop: id, files }, '*');
  window.addEventListener('resize', fit);
  fit();
  window.addEventListener('focus', () => ui.contentWindow.focus());
  window.addEventListener('message', (e) => { if (e.data === 'stagebay:focus') ui.contentWindow.focus(); });
})();
