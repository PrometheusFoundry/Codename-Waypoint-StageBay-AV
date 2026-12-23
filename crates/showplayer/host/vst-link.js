// A cue's sound through its plug-ins, in a worker: from the audio thread to StageBay and back, past the page's own
// thread and the window's (link.rs). Without that link each block goes as a request to the host, which is slower.
'use strict';
onmessage = (e) => {
  const { id, link, port } = e.data;
  let waiting = [], ws = null;
  const direct = () => {
    let busy = false;
    const pump = async () => {
      if (busy) return;
      busy = true;
      while (waiting.length) {
        const blocks = waiting; waiting = [];
        const all = new Float32Array(blocks.reduce((n, b) => n + b.length, 0));
        let at = 0; for (const b of blocks) { all.set(b, at); at += b.length; }
        const r = await fetch(`/__vst?port=${id}`, { method: 'POST', body: all }).catch(() => null);
        if (!r || !r.ok) { port.close(); return; }
        const back = new Float32Array(await r.arrayBuffer());
        if (back.length) port.postMessage(back, [back.buffer]);
      }
      busy = false;
    };
    port.onmessage = (m) => { keep(m.data); pump(); };
    pump();
  };
  // A long stall is cut out, or the sound would stay that much late for the rest of the cue.
  const keep = (b) => { waiting.push(b); if (waiting.length > 32) waiting.shift(); };
  port.onmessage = (m) => keep(m.data);
  if (!link) return direct();
  let open = false;
  try { ws = new WebSocket(link + id); } catch { return direct(); }
  ws.binaryType = 'arraybuffer';
  ws.onopen = () => {
    open = true;
    for (const b of waiting) ws.send(b);
    waiting = [];
    port.onmessage = (m) => { if (ws.readyState === 1 && ws.bufferedAmount < 32 * m.data.byteLength) ws.send(m.data); };
  };
  ws.onmessage = (m) => { const back = new Float32Array(m.data); port.postMessage(back, [back.buffer]); };
  ws.onclose = () => { if (open) port.close(); else { postMessage('no link'); direct(); } };
};
