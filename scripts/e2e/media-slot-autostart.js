// The Cues page starts a media cue before the Media Server page was ever opened: the slot script must start the
// player by itself and hold the cue until both player pages have linked up. Runs the real media-server-slot.js
// against small stand-ins for the page (no browser needed). Run: node scripts/e2e/media-slot-autostart.js
'use strict';
const fs = require('fs'), vm = require('vm'), assert = require('assert'), path = require('path');
const src = fs.readFileSync(path.join(__dirname, '../../apps/desktop-ui/media-server-slot.js'), 'utf8');

function make({ tauri = true } = {}) {
  const listeners = {}, timers = [], created = [], posted = [];
  const el = (tag) => {
    const e = { tag, style: {}, remove() { e.removed = true; }, focus() {}, contentWindow: { postMessage: (m) => { if (m && m.stagebayMedia) posted.push(m); }, frames: [{ postMessage() {} }] } };
    created.push(e); return e;
  };
  const win = {
    addEventListener: (t, f) => (listeners[t] = listeners[t] || []).push(f),
    focus() {},
    __TAURI_INTERNALS__: tauri ? { convertFileSrc: (_p, scheme) => `${scheme}://localhost/` } : undefined,
  };
  const ctx = {
    window: win, console, HTMLElement: class {}, MessageChannel: class { constructor() { this.port1 = {}; this.port2 = {}; } },
    document: { createElement: el, body: { appendChild() {} }, addEventListener() {}, querySelector: () => null },
    customElements: { define() {} }, sessionStorage: { setItem() {}, getItem: () => null },
    setTimeout: (f, ms) => { timers.push({ f, ms }); return timers.length; }, clearTimeout() {},
    ResizeObserver: class { observe() {} disconnect() {} },
  };
  ctx.globalThis = ctx; vm.createContext(ctx); vm.runInContext(src, ctx);
  const loaded = (role, source) => listeners.message.forEach((f) => f({ source, data: { stagebayLoaded: role } }));
  const run = (id) => ({ op: 'run', id, cue: { type: 'audio', props: {} } });
  return { win, created, posted, timers, loaded, run };
}

// 1. No desktop shell: nothing to start, the Cues page is told so.
{ const t = make({ tauri: false }); assert.strictEqual(t.win.stagebayMedia(t.run(1)), false); assert.strictEqual(t.created.length, 0); }

// 2. A stop with no player running starts nothing.
{ const t = make(); assert.strictEqual(t.win.stagebayMedia({ op: 'stop', id: 1 }), true); assert.strictEqual(t.created.length, 0); }

// 3. A start boots the player (operator page and playback page) and waits; nothing is posted yet.
{
  const t = make();
  assert.strictEqual(t.win.stagebayMedia(t.run(1)), true);
  assert.deepStrictEqual(t.created.map((e) => e.id), ['stagebay-media-frame', 'stagebay-media-engine']);
  assert.strictEqual(t.posted.length, 0, 'the cue waits for the player');
  // A second start while booting also waits, in order; a panic drops what was waiting.
  t.win.stagebayMedia(t.run(2));
  const [frame, engine] = t.created;
  t.loaded('ui', frame.contentWindow.frames[0]);
  assert.strictEqual(t.posted.length, 0, 'one page loaded is not enough');
  t.loaded('pb', engine.contentWindow);
  assert.strictEqual(t.posted.length, 0, 'the pages are linking, not linked');
  const flush = t.timers[t.timers.length - 1];
  flush.f();
  assert.deepStrictEqual(t.posted.map((m) => m.stagebayMedia.id), [1, 2], 'both cues arrive in order once linked');
  // Linked: the next message goes straight in.
  t.win.stagebayMedia(t.run(3));
  assert.strictEqual(t.posted.length, 3);
}

// 4. A panic while the player boots drops the waiting start.
{
  const t = make();
  t.win.stagebayMedia(t.run(1)); t.win.stagebayMedia({ op: 'stopAll' });
  const [frame, engine] = t.created;
  t.loaded('ui', frame.contentWindow.frames[0]); t.loaded('pb', engine.contentWindow);
  t.timers[t.timers.length - 1].f();
  assert.strictEqual(t.posted.length, 0, 'a stopped start does not play late');
}
console.log('media-slot-autostart: all checks passed');
