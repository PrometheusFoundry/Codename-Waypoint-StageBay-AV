// Script cue worker (stage 9b). Runs one user script in a Web Worker with nothing but a tiny API.
// Layers: (1) the worker has no Node access (the app turns it off); (2) this file removes network, file, worker, timer and code-building
// features from the worker before the script is compiled; (3) the script can only call start / stop / arm / disarm / log, each a message
// the playback window checks; (4) the playback window ends the worker after 1 second; (5) main refuses every http, https, ws, ftp and XHR request.
(function () {
  'use strict';
  const BLOCK = ['fetch', 'XMLHttpRequest', 'WebSocket', 'WebTransport', 'EventSource', 'importScripts', 'Worker', 'SharedWorker', 'indexedDB', 'caches', 'BroadcastChannel',
    'Request', 'Response', 'RTCPeerConnection', 'navigator', 'postMessage', 'setTimeout', 'setInterval', 'setImmediate', 'eval', 'Function', 'FileReaderSync', 'WebAssembly', 'SharedArrayBuffer', 'Atomics'];

  function lockdown(g) {
    const protos = [Function.prototype, Object.getPrototypeOf(async function () {}), Object.getPrototypeOf(function* () {}), Object.getPrototypeOf(async function* () {})]; // before Function is removed
    for (let o = g; o; o = Object.getPrototypeOf(o)) {
      for (const k of BLOCK) {
        if (!Object.prototype.hasOwnProperty.call(o, k)) continue;
        try { Object.defineProperty(o, k, { value: undefined, writable: false, configurable: false }); } catch { try { delete o[k]; } catch {} }
      }
    }
    // Code can still be built through a function's .constructor: remove that road too.
    for (const p of protos) { try { Object.defineProperty(p, 'constructor', { value: undefined, writable: false, configurable: false }); } catch {} }
  }

  // post: sends a message to the playback window. Returns after the script finished or threw.
  function run(code, cue, post, F) {
    const send = (op) => (ref) => post({ t: 'cmd', op, ref: String(ref).slice(0, 100) });
    const api = Object.freeze({ start: send('start'), stop: send('stop'), arm: send('arm'), disarm: send('disarm'), log: (text) => post({ t: 'log', text: String(text).slice(0, 200) }) });
    try {
      if (/\bimport\b/.test(code)) throw new Error('"import" is not allowed in scripts');
      const fn = F('api', 'cue', '"use strict";\n' + code); // compiled before lockdown removes Function; only this compiled function runs afterwards
      lockdown(globalThis);
      fn(api, Object.freeze({ number: String(cue && cue.number || ''), name: String(cue && cue.name || '') }));
      post({ t: 'done' });
    } catch (e) { post({ t: 'error', message: String(e && e.message || e).slice(0, 200) }); }
  }

  if (typeof globalThis.__SCRIPT_TEST__ !== 'undefined') globalThis.__scriptHost = { lockdown, run, BLOCK }; // unit tests
  else if (typeof importScripts === 'function') { // a real worker
    const post = self.postMessage.bind(self), F = Function; let ran = false;
    self.onmessage = (e) => { if (ran) return; ran = true; run(String(e.data && e.data.code || ''), e.data && e.data.cue, post, F); };
  }
})();
