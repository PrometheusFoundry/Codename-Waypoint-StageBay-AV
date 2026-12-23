// Stands in for Flashback's preload.js: the same `window.sp` API, answered by StageBay's Rust host instead of
// Electron. Loaded before every other script of index.html and playback.html. The channel names are the ones
// main.js used, so the Rust side reads like the original.
(function () {
  'use strict';
  const role = /playback\.html$/.test(location.pathname) ? 'pb' : 'ui';
  const base = new URL('/', location.href).href;
  const listeners = new Map();
  const on = (channel, fn) => { if (!listeners.has(channel)) listeners.set(channel, []); listeners.get(channel).push(fn); };
  const emit = (channel, args) => { for (const fn of listeners.get(channel) || []) { try { fn(...args); } catch (e) { console.error(channel, e); } } };

  async function call(op, ...args) {
    const r = await fetch(`${base}__rpc/${op}`, { method: 'POST', body: JSON.stringify(args) });
    const v = await r.json();
    if (!r.ok) throw new Error((v && v.error) || `${op}: ${r.status}`);
    return v;
  }
  // Messages whose order matters (OSC feedback, lighting frames, log lines): one request at a time, batched.
  let queue = [], busy = false;
  function post(op, ...args) {
    return new Promise((resolve, reject) => { queue.push({ op, args, resolve, reject }); pump(); });
  }
  async function pump() {
    if (busy || !queue.length) return;
    busy = true;
    const batch = queue; queue = [];
    try { const out = await call('batch', batch.map((b) => [b.op, b.args])); batch.forEach((b, i) => b.resolve(out[i])); }
    catch (e) { batch.forEach((b) => b.reject(e)); }
    busy = false; pump();
  }
  const tell = (op, ...args) => { post(op, ...args).catch(() => {}); };

  // Events from the host: a request that waits until there is something to say.
  (async function listen() {
    let after = -1;
    for (;;) {
      try {
        const r = await fetch(`${base}__events?role=${role}&after=${after}`), d = await r.json();
        const first = after < 0; after = d.seq;
        for (const [channel, args] of d.events) emit(channel, args);
        if (first) window.addEventListener('load', () => tell('page:ready', role), { once: true }), document.readyState === 'complete' && tell('page:ready', role);
      } catch { await new Promise((r) => setTimeout(r, 500)); }
    }
  })();

  const mediaUrl = (p) => (p ? `${base}__media?p=${encodeURIComponent(p)}` : '');
  const CHUNK = 8 * 1024 * 1024, MAX_WAVE = 1.5 * 1024 * 1024 * 1024;
  async function readMedia(file) {
    try {
      const st = await call('media:size', file);
      if (st.error) return st;
      if (st.size > MAX_WAVE) return { error: 'File too large for a waveform (over 1.5 GB)' };
      const data = new Uint8Array(st.size);
      for (let at = 0; at < st.size;) {
        const r = await fetch(mediaUrl(file), { headers: { Range: `bytes=${at}-${Math.min(st.size, at + CHUNK) - 1}` } });
        if (!r.ok) return { error: `read failed (${r.status})` };
        const part = new Uint8Array(await r.arrayBuffer());
        if (!part.length) return { error: 'read failed (empty answer)' };
        data.set(part, at); at += part.length;
      }
      return { data };
    } catch (e) { return { error: e.message }; }
  }

  // Some web views have no audio device list outside a secure address: the page then plays on the default output.
  if (!navigator.mediaDevices) {
    const none = new EventTarget();
    none.enumerateDevices = async () => [];
    none.getUserMedia = none.getDisplayMedia = async () => { throw new Error('No audio device list here'); };
    Object.defineProperty(navigator, 'mediaDevices', { value: none });
  }

  // The browser gives each address its own ids for the sound devices, and names them only to a page that may use the
  // microphone. The playback page is the one that plays: its list counts, and the operator page shows that list.
  if (role === 'pb') {
    let named = false;
    const list = navigator.mediaDevices.enumerateDevices.bind(navigator.mediaDevices);
    const publish = async () => {
      let l = await list();
      if (!named && !l.some((d) => d.label)) {
        named = true;
        try { (await navigator.mediaDevices.getUserMedia({ audio: true })).getTracks().forEach((t) => t.stop()); l = await list(); navigator.mediaDevices.dispatchEvent(new Event('devicechange')); }
        catch (e) { tell('log:write', 'WARN', `Sound outputs have no names, only the default one can be used: ${e.message}`); }
      }
      tell('devices:put', l.map(({ deviceId, groupId, kind, label }) => ({ deviceId, groupId, kind, label })));
    };
    navigator.mediaDevices.addEventListener('devicechange', () => publish().catch(() => {}));
    publish().catch(() => {});
  } else {
    navigator.mediaDevices.enumerateDevices = () => call('devices:get');
    on('devices:changed', () => navigator.mediaDevices.dispatchEvent(new Event('devicechange')));
  }

  // A cue's sound through its plug-ins: blocks leave the audio thread by a port, and each request to the host takes all
  // that are waiting and brings back what is ready.
  async function vstOpenPort({ req, chain }) {
    const id = await call('vst:open-port', chain).catch(() => null);
    // No helper: the page then plays the cue without plug-ins, as when it stops half way.
    if (!id) emit('vst:event', [{ ev: 'host-exit', reason: '(it did not start)' }]);
    const { port1, port2 } = new MessageChannel();
    let waiting = [], busy = false;
    port1.onmessage = async (e) => {
      // A long stall is cut out, or the sound would stay that much late for the rest of the cue.
      waiting.push(e.data); if (waiting.length > 32) waiting.shift();
      if (busy) return;
      busy = true;
      while (waiting.length) {
        const blocks = waiting; waiting = [];
        const all = new Float32Array(blocks.reduce((n, b) => n + b.length, 0));
        let at = 0; for (const b of blocks) { all.set(b, at); at += b.length; }
        const r = await fetch(`${base}__vst?port=${id}`, { method: 'POST', body: all }).catch(() => null);
        if (!r || !r.ok) { port1.close(); return; }
        const back = new Float32Array(await r.arrayBuffer());
        if (back.length) port1.postMessage(back, [back.buffer]);
      }
      busy = false;
    };
    window.dispatchEvent(new MessageEvent('message', { data: { spVstPort: { req, portId: id } }, ports: [port2], source: window }));
  }

  const inv = (op) => (...a) => call(op, ...a);
  const say = (op) => (...a) => tell(op, ...a);
  window.sp = {
    listDisplays: inv('displays:list'), placeOutput: inv('output:place'), closeOutput: inv('output:close'), outputSourceId: inv('output:source-id'),
    pickMedia: inv('dialog:media'), pickFile: inv('dialog:file'), pickFolder: inv('dialog:folder'),
    openShow: inv('show:open'), saveShow: inv('show:save'), autosave: inv('show:autosave'), packageShow: inv('show:package'),
    onPackageProgress: (fn) => on('package:progress', fn),
    filesExist: inv('files:exist'), readMedia,
    peaksGet: inv('peaks:get'), peaksPut: inv('peaks:put'), peaksFFmpeg: inv('peaks:ffmpeg'), onPeaksProgress: (fn) => on('peaks:progress', fn),
    confirm: inv('confirm'), getPrefs: inv('prefs:get'), setOsc: inv('prefs:set-osc'),
    verSave: inv('ver:save'), verList: inv('ver:list'), verRead: inv('ver:read'),
    tplList: inv('tpl:list'), tplRead: inv('tpl:read'), tplSave: inv('tpl:save'), tplDelete: inv('tpl:delete'),
    scriptGet: inv('script:get'), scriptSet: inv('script:set'),
    dmxSend: (spec) => post('dmx:send', spec), netSend: (spec) => call('net:send', spec), netGet: inv('net:get'), netSet: inv('net:set'),
    patchGet: inv('patch:get'), midiGet: inv('midi:get'), midiSet: inv('midi:set'),
    oscReply: say('osc:reply'), oscFeedback: say('osc:feedback'), pbBeat: say('pb:beat'), outputsRestored: say('outputs:restored'),
    closeConfirmed: say('app:close-confirmed'), setTitle: () => {},
    pathForFile: (f) => { const p = dropped.get(fileKey(f)); if (!p) dropHint(); return p || ''; },
    metrics: inv('app:metrics'), log: say('log:write'),
    menuGet: async () => { const m = await call('menu:get'); readKeys(m); return m; }, menuClick,
    logsOpen: inv('logs:open'), logsReport: inv('logs:report'), logsDir: inv('logs:dir'),
    mediaAvailable: inv('media:available'), mediaProbe: inv('media:probe'), mediaConvert: inv('media:convert'), mediaHw: inv('media:hw'),
    mediaExists: inv('media:exists'), mediaThumb: inv('media:thumb'), mediaFind: inv('media:find'), onMediaProgress: (fn) => on('media:progress', fn),
    recoveryPut: inv('recovery:put'), recoveryGet: inv('recovery:get'), recoveryClear: inv('recovery:clear'),
    powerBlock: say('power:block'), listFonts: inv('fonts:list'),
    vstStatus: inv('vst:status'), vstScan: inv('vst:scan'), vstCmd: inv('vst:cmd'), vstSetFolders: inv('vst:set-folders'), vstSetFavorites: inv('vst:set-favorites'),
    vstOpenPort, vstClosePort: say('vst:close-port'), vstOn: (fn) => on('vst:event', fn),
    on,
  };

  // A page never learns where a dropped file is on disk, and Flashback asks for the path at once. So the drop is held
  // back, StageBay's window looks the paths up (player/win.rs), and then the same drop is given to Flashback.
  const dropped = new Map(), fileKey = (f) => [f.name, f.size, f.lastModified].join('|');
  function holdDrops(w) {
    w.addEventListener('drop', async (e) => {
      const files = e.isTrusted || e.stagebayTest ? [...((e.dataTransfer && e.dataTransfer.files) || [])] : [];
      if (!files.length) return;
      e.preventDefault(); e.stopImmediatePropagation();
      const { target, clientX, clientY, ctrlKey, shiftKey, altKey } = e, id = `${Date.now()}-${Math.random().toString(36).slice(2)}`;
      const again = new w.DataTransfer(); for (const f of files) again.items.add(f);
      parent.stagebayDrop(id, files);
      const paths = await call('drop:paths', id).catch(() => []);
      dropped.clear();
      // Folders have no File entry of their own kind: Flashback skips what is not media.
      files.forEach((f, i) => { if (paths[i]) dropped.set(fileKey(f), paths[i]); });
      target.dispatchEvent(new w.DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: again, clientX, clientY, ctrlKey, shiftKey, altKey }));
    }, true);
  }
  holdDrops(window);
  let hinted = 0;
  function dropHint() {
    if (Date.now() - hinted < 2000) return; hinted = Date.now();
    if (window.app && app.toast) app.toast('StageBay could not find where that file is on disk: use Media… (Ctrl+I).', 'error');
  }

  // The link between the two pages comes from StageBay's window (flashback-slot.js). Flashback only accepts a port from
  // its own window, so it is handed on as such.
  window.addEventListener('message', (e) => {
    if (e.source !== window.top || !e.data || !e.data.stagebayPort || !e.ports[0]) return;
    window.dispatchEvent(new MessageEvent('message', { data: { spPbPort: e.data.stagebayPort }, ports: [e.ports[0]], source: window }));
  });
  window.addEventListener('load', () => { if (role === 'ui' && window.app) { keepFile(); addButtons(); } window.top.postMessage({ stagebayLoaded: role }, '*'); });
  // Flashback's toolbar has no button for these two, and there is no other way to add them.
  function addButtons() {
    const after = document.querySelector('#toolbar [title="Add Network cue"]');
    for (const t of ['script', 'light']) {
      const { icon, label } = Model.TYPES[t], b = after.cloneNode(true);
      b.title = `Add ${label} cue`; b.replaceChildren(h('span', { class: 'ico' }, Icon(icon, 15)), label);
      b.addEventListener('click', () => app.addCue(t));
      after.after(b);
    }
  }
  // An operator screen that comes back after a crash gets its show from the playback page, but not the name of its
  // file: it then asked for a new one at the next save. The host keeps that name.
  function keepFile() {
    const before = call('show:file-was').catch(() => null);
    let file = app.file, back = false;
    Object.defineProperty(app, 'file', {
      get: () => file,
      set(f) {
        file = f;
        if (!app.adopted || back) return tell('show:file-is', f);
        back = true;
        before.then((was) => { if (was && !file) { app.file = was; app.updateTitle(); } });
      },
    });
  }

  // The output preview asks for a window capture, which would open the browser's own chooser. Here the host takes the
  // picture of that output, and the page gets it as the same kind of stream.
  if (role === 'ui') {
    let asked = null;
    const sourceId = window.sp.outputSourceId;
    window.sp.outputSourceId = async (name) => { asked = await sourceId(name); return asked; };
    navigator.mediaDevices.getDisplayMedia = async () => {
      const name = asked; asked = null;
      if (!name) throw new Error('no output chosen');
      const canvas = document.createElement('canvas'), cx = canvas.getContext('2d');
      const draw = async () => {
        const r = await fetch(`${base}__picture?w=${encodeURIComponent(name)}`);
        if (!r.ok) return false;
        const b = await r.arrayBuffer(), [w, h] = new Uint32Array(b, 0, 2);
        if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
        cx.putImageData(new ImageData(new Uint8ClampedArray(b, 8), w, h), 0, 0);
        return true;
      };
      if (!(await draw())) throw new Error('no picture of this output');
      const stream = canvas.captureStream(), track = stream.getVideoTracks()[0];
      (async () => {
        let took = 0;
        while (track.readyState === 'live') {
          // A large output takes longer to draw: the preview then slows down, not the show.
          await new Promise((r) => setTimeout(r, Math.max(80, 3 * took)));
          const from = performance.now();
          // A hidden output (its display is unplugged) has no picture for a while.
          if (!(await draw().catch(() => false))) await new Promise((r) => setTimeout(r, 1000));
          else took = performance.now() - from;
        }
      })();
      return stream;
    };
  }

  // Output and cart windows: the host is told which one is coming just before the window is asked for.
  // A show that opens closes its outputs and opens them again at once, under the same names. So a close is finished
  // before anything else happens, and the browser never gets the same name twice: it would hand out the dying window.
  const realOpen = window.open.bind(window);
  let opened = 0;
  const now = (op, name) => {
    const x = new XMLHttpRequest();
    x.open('POST', `${base}__rpc/${op}`, false);
    x.send(JSON.stringify([name]));
    return x.status === 200 && x.responseText;
  };
  window.open = (url, name, features) => {
    if (now('window:next', String(name || '')) !== 'true') return null;
    const win = realOpen(url || 'about:blank', `${name}~${++opened}`, features);
    if (win) { win.close = () => { now('output:close', name); }; if (/^cart:/.test(name)) holdDrops(win); }
    return win;
  };

  // Local files come from the host, not from file:// addresses.
  // Flashback forgot two tabs in its list of all tabs, so a Light or Script cue could not be edited at all.
  window.stagebayPatchModel = () => {
    Model.fileUrl = mediaUrl;
    for (const t of ['light', 'script']) if (!Model.ALL_TABS.includes(t)) Model.ALL_TABS.push(t);
    // Its versions and templates windows call a helper they never defined, so none of them opened.
    window.h = (tag, props = {}, ...kids) => {
      const el = document.createElement(tag);
      for (const [k, v] of Object.entries(props)) {
        if (v == null) continue;
        if (k === 'class') el.className = v;
        else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
        else el.setAttribute(k, v);
      }
      el.append(...kids.flat().filter((kid) => kid != null));
      return el;
    };
  };

  // ---------- menu keys ----------
  // Electron ran the menu shortcuts itself; here the page does.
  let keys = new Map();
  function readKeys(items) {
    if (role !== 'ui') return;
    keys = new Map();
    (function walk(list) { for (const i of list || []) { if (i.submenu) walk(i.submenu); else if (i.accel && i.key) keys.set(i.accel.toLowerCase(), i); } })(items);
  }
  // Zoom belongs to the frame around the page (host.js).
  on('menu', (cmd) => { if (/^zoom-/.test(cmd)) parent.stagebayZoom(cmd); });
  // A show opened from the file manager. The welcome screen steps aside, unless it offers an unsaved show: that is answered first.
  let openNext = null;
  on('show:asked', async (file) => {
    const waiting = openNext; openNext = file;
    if (waiting) return;
    const wait = () => new Promise((r) => setTimeout(r, 200));
    while (!window.app || !(app.startupShown || app.adopted)) await wait();
    // A closed dialog stays in the page, hidden.
    const welcome = (part = '') => document.querySelector(`#modalBack:not(.hidden) .mbody.start${part}`);
    for (let i = 0; i < 5 && !app.adopted && !document.querySelector('.mbody.start'); i++) await wait();
    while (welcome(' .recover')) await wait();
    if (welcome()) app.closeModal();
    file = openNext; openNext = null;
    app.open(file);
  });
  on('app:request-close', () => tell('app:close-seen'));
  function menuClick(id) { tell('menu:click', id); }
  window.addEventListener('keydown', (e) => {
    // A browser reload would drop every running cue.
    if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && e.code === 'KeyR')) e.preventDefault();
    else if (e.defaultPrevented) return;
    if (role !== 'ui' || !(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = /^Key/.test(e.code) ? e.code.slice(3) : /^Digit/.test(e.code) ? e.code.slice(5) : e.key;
    const it = keys.get(`ctrl+${e.shiftKey ? 'shift+' : ''}${k}`.toLowerCase());
    if (it) { e.preventDefault(); if (it.enabled) menuClick(it.id); }
  });
  // Flashback's own right-click menus stay; the browser's (Back, Reload, Print) never shows.
  window.addEventListener('contextmenu', (e) => e.preventDefault());
  window.addEventListener('error', (e) => tell('log:write', 'ERROR', `${role}: ${e.message} (${String(e.filename || '').split('/').pop()}:${e.lineno})`));
  window.addEventListener('unhandledrejection', (e) => tell('log:write', 'ERROR', `${role}: ${(e.reason && e.reason.message) || e.reason}`));
})();
