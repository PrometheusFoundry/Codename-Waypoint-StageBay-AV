// Every function of Flashback inside StageBay that player-browser.js does not touch: all cue types, fades, triggers,
// carts, MIDI, templates, versions, relink, package, checks and settings. One failure does not stop the others.
//   cargo build -p cablepath-showplayer --examples && node scripts/e2e/player-functions.js [part of a name]
// Synthetic media, pretend windows, dialogs and MIDI ports. Needs playwright and ffmpeg.
'use strict';
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert'), dgram = require('dgram');
const root = path.join(__dirname, '..', '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'player-')), port = 4712;
const at = (n) => path.join(dir, n), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const clip = at('Clip.webm'), tone = at('Tone.wav'), pic = at('Red.png'), mid = at('Notes.mid'), show = at('functions.stagebay-media');
const wait = async (what, fn, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await fn()) return; await sleep(60); } throw new Error(`never happened: ${what}`); };
const osc = (address) => { const pad = (s) => { const b = Buffer.alloc((s.length & ~3) + 4); b.write(s); return b; }; return Buffer.concat([pad(address), pad(',')]); };

// MIDI ports of this test. They live in the playback page.
const midi = () => {
  const input = { name: 'Test In', onmidimessage: null }, output = { name: 'Test Out', send: (b) => window.midiSent.push([...b]) };
  window.midiSent = []; window.midiIn = (b) => input.onmidimessage && input.onmidimessage({ data: new Uint8Array(b) });
  navigator.requestMIDIAccess = async () => ({ inputs: new Map([['i', input]]), outputs: new Map([['o', output]]) });
};

(async () => {
  const ff = (...a) => execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'lavfi', ...a]);
  ff('-i', 'testsrc2=s=640x360:r=30:d=8', '-f', 'lavfi', '-i', 'sine=440:d=8', '-c:v', 'libvpx', '-c:a', 'libvorbis', clip);
  ff('-i', 'sine=440:d=6', '-ac', '2', tone); ff('-i', 'color=red:s=320x180', '-frames:v', '1', pic);
  // One track, 480 ticks: note on, 480 ticks later note off.
  fs.writeFileSync(mid, Buffer.from('4d546864000000060000000101e04d54726b0000000d00903c648360803c4000ff2f00', 'hex'));
  const srv = spawn(path.join(root, 'target/debug/examples/serve'), [String(port), at('data')], { env: { ...process.env, PICK: [clip, tone, pic].join(';'), SAVE: show, FOLDER: at('found') } });
  let said = ''; srv.stdout.on('data', (d) => { said += d; });
  const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required', '--site-per-process', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--disable-features=ThrottleUnimportantFrameTimers,ThrottleDisplayNoneAndVisibilityHiddenCrossOriginIframes'] });
  const failed = []; let passed = 0;
  try {
    await wait('server', () => /ready/.test(said));
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 950 }, permissions: ['midi', 'midi-sysex', 'microphone'] });
    await ctx.addInitScript(midi);
    const page = await ctx.newPage(), errors = []; page.setDefaultTimeout(4000);
    const listen = (p) => { p.on('pageerror', (e) => errors.push(e.message)); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); }); };
    listen(page); ctx.on('page', listen);
    await page.goto(`http://stagebay.localhost:${port}/__test/stagebay`);
    const frame = (re) => page.frames().find((f) => re.test(f.url()));
    await wait('the pages', () => frame(/index\.html/) && frame(/playback\.html/));
    const ui = frame(/index\.html/), pb = frame(/playback\.html/);
    await ui.getByText('New session').click();

    // ---- helpers ----
    const add = (type, props = {}) => ui.evaluate(([type, props]) => { const c = Model.createCue(type, { number: Model.nextNumber(app.show.cues), ...props }); app.insertCues([c], { append: true }); return c.id; }, [type, props]);
    const fire = (id) => ui.evaluate((id) => app.pb('fireOrResume', { id }), id);
    const run = (id) => pb.evaluate((id) => { const r = playback.engine.runs.get(id); return r ? r.state : ''; }, id);
    const running = (id, what = 'the cue runs') => wait(what, async () => /play|run/.test(await run(id)));
    const gone = (id, what = 'the cue ends', ms) => wait(what, async () => !(await run(id)), ms);
    const cue = (id) => ui.evaluate((id) => app.find(id), id);
    const set = (id, props) => ui.evaluate(([id, props]) => app.editMany([app.find(id)], props), [id, props]);
    const out = () => ctx.pages().find((p) => p !== page && !p.isClosed());
    const layer = (sel, fn, arg) => out().evaluate(([sel, fn, arg]) => { const e = document.querySelector(sel); return e && (0, eval)(`(${fn})`)(e, arg); }, [sel, fn.toString(), arg]).catch(() => null);
    const clear = async () => {
      await ui.evaluate(() => { app.closeModal(); app.setPage('edit', { skipCheck: true }); app.setView('list'); app.pb('hardStop'); app.show.cues.splice(0); app.selection.clear(); app.afterStructure(); });
      await wait('silence', () => pb.evaluate(() => !playback.engine.runs.size && !playback.show.cues.length));
    };
    const toasts = () => ui.evaluate(() => document.getElementById('toasts').innerText);
    const only = process.argv[2];
    const check = async (name, fn) => {
      if (only && !name.includes(only)) return;
      errors.length = 0;
      try {
        await clear(); await fn();
        assert.deepEqual(errors, [], 'errors in the console');
        passed++; console.log(`ok    ${name}`);
      } catch (e) { failed.push(name); console.log(`FAIL  ${name}: ${e.message.split('\n').slice(0, 6).join(' ')}${errors.length ? ` [console: ${errors.slice(0, 3).join(' | ')}]` : ''} [toasts: ${(await toasts().catch(() => '')).slice(-200)}]`); }
    };

    // ---- cues ----
    await check('image cue with crop, blend and effects', async () => {
      const id = await add('image', { file: pic, cropL: 10, blend: 'screen', brightness: 50, rotation: 15, opacity: 0.5 });
      await fire(id); await running(id);
      await wait('the picture', () => layer('img', (e) => e.naturalWidth === 320));
      const css = await out().evaluate(() => [...document.querySelectorAll('body *')].map((e) => { const s = getComputedStyle(e); return [s.clipPath, s.mixBlendMode, s.filter, s.opacity, s.transform].join(' '); }).join('\n'));
      assert.match(css, /inset\(/); assert.match(css, /screen/); assert.match(css, /brightness\(0\.5\)/); assert.match(css, /matrix\(0\.9659/);
    });
    await check('timer cue counts down', async () => {
      const id = await add('timer', { timerFrom: 65 });
      await fire(id); await running(id);
      await wait('1:0x on the output', async () => /1:0[0-4]/.test(await out().evaluate(() => document.body.innerText)));
    });
    await check('clock text cue', async () => {
      const id = await add('text', { textMode: 'clock', text: 'Now {t}' });
      await fire(id); await running(id);
      await wait('the time on the output', async () => /Now \d\d:\d\d:\d\d/.test(await out().evaluate(() => document.body.innerText)));
    });
    await check('fade cue: volume, opacity, then stop', async () => {
      const v = await add('video', { file: clip, duration: 8 }), f = await add('fade', { target: v, duration: 0.8 });
      await fire(v); await running(v); await sleep(500); await fire(f);
      await wait('half faded', () => pb.evaluate((v) => { const r = playback.engine.runs.get(v); return !!r && +r.layer.style.opacity > 0.1 && +r.layer.style.opacity < 0.9; }, v));
      await gone(v, 'the faded cue stops', 3000);
    });
    await check('wait, auto-continue, auto-follow, pre-wait and post-wait', async () => {
      const a = await add('wait', { duration: 0.4, continueMode: 'auto-follow' }), b = await add('wait', { duration: 3, preWait: 0.3, postWait: 0.3, continueMode: 'auto-continue' }), c = await add('wait', { duration: 3 });
      await fire(a); await running(a); assert.equal(await run(b), '');
      await wait('the next cue follows', () => run(b)); assert.equal(await run(c), '');
      await wait('the third one continues', () => run(c), 3000); assert.ok(await run(b));
    });
    await check('group cues: all at once, one after the other, playlist', async () => {
      const make = (mode) => ui.evaluate((mode) => { const w = () => Model.createCue('wait', { duration: 0.5 }); const g = Model.createCue('group', { mode, children: [w(), w()] }); app.insertCues([g], { append: true }); return [g.id, ...g.children.map((c) => c.id)]; }, mode);
      const [g, a, b] = await make('parallel'); await fire(g);
      await wait('both children', async () => (await run(a)) && (await run(b))); await gone(g);
      const modes = await ui.evaluate(() => { app.selection = new Set([app.show.cues[0].id]); app.inspector.render(); return [...document.querySelectorAll('#inspector select, .inspector select')].flatMap((s) => [...s.options].map((o) => o.value)); });
      const seq = modes.find((m) => /playlist/i.test(m)); assert.ok(seq, `no playlist mode in ${modes}`);
      const [p, c, d] = await make(seq); await fire(p);
      await wait('the first', () => run(c)); assert.equal(await run(d), ''); await wait('then the second', async () => !(await run(c)) && (await run(d)));
    });
    await check('start, pause, stop, go to', async () => {
      const v = await add('audio', { file: tone, duration: 6 });
      const [s, p, x, g] = [await add('start', { target: v }), await add('pause', { target: v }), await add('stop', { target: v, fadeTime: 0.2 }), await add('goto', { target: v })];
      await fire(s); await running(v); await fire(p); await wait('paused', async () => (await run(v)) === 'paused');
      await fire(v); await running(v, 'resumed'); await fire(x); await gone(v);
      await fire(g); await wait('standby on the target', () => ui.evaluate((v) => app.playhead === v, v));
    });
    await check('arm, disarm, load, target, reset', async () => {
      const v = await add('audio', { file: tone, duration: 6 }), w = await add('wait', { duration: 0.2 });
      const [d, a, l, t, r] = [await add('disarm', { target: v }), await add('arm', { target: v }), await add('load', { target: v, loadTime: 3 }), await add('retarget', { target: 0, newTarget: w }), await add('reset', { target: v })];
      const st = await add('stop', { target: v }); await set(t, { target: st });
      await fire(d); await wait('disarmed', async () => (await cue(v)).armed === false);
      await fire(a); await wait('armed', async () => (await cue(v)).armed === true);
      await fire(l); await wait('loaded', () => run(v)); await fire(v); await running(v);
      await wait('it started at 3 s', () => pb.evaluate((v) => { const s = playback.engine.state().runs.find((r) => r.id === v || (r.cue && r.cue.id === v)); return s && Object.values(s).some((n) => typeof n === 'number' && n >= 3 && n < 5); }, v));
      await fire(t); await wait('a new target', async () => (await cue(st)).target === w);
      await fire(r); await gone(v, 'reset stops it');
    });
    await check('devamp leaves a loop', async () => {
      const v = await add('audio', { file: tone, duration: 6, start: 0, end: 0.7, loops: 0 }), d = await add('devamp', { target: v });
      await fire(v); await running(v); await sleep(1800); assert.ok(await run(v), 'it loops'); await fire(d); await gone(v, 'the loop ends', 2500);
    });
    await check('loops and slices', async () => {
      const v = await add('audio', { file: tone, duration: 6, start: 1, end: 1.5, loops: 3 });
      await fire(v); await running(v); await sleep(1000); assert.ok(await run(v)); await gone(v, 'after three passes', 2500);
      const s = await add('audio', { file: tone, duration: 6, slices: [{ start: 0, end: 0.4, loops: 2 }, { start: 3, end: 3.4, loops: 1 }] });
      await fire(s); await running(s); await sleep(800); assert.ok(await run(s)); await gone(s, 'after its slices', 2500);
    });
    await check('sound: trim, pan, automation, EQ, compressor, denoise, de-esser', async () => {
      const id = await add('audio', { file: tone, duration: 6, pan: -1, gainAutoOn: true, gainAuto: [{ t: 0, db: 0 }, { t: 6, db: -20 }], hpfOn: true, lpfOn: true, eqOn: true, eqMid: 6, compOn: true, denoiseOn: true, deessOn: true });
      await fire(id); await running(id);
      await wait('sound leaves the chain', async () => pb.evaluate((id) => { const g = playback.engine.runs.get(id).g; if (!window.tap) { window.tap = g.ctx.createAnalyser(); g.makeup.connect(window.tap); } const v = new Float32Array(2048); window.tap.getFloatTimeDomainData(v); return v.some((x) => Math.abs(x) > 0.01); }, id));
    });
    await check('extra effect slot: notch removes the tone, echo sets delay and mix, off is transparent', async () => {
      const rms = (id) => pb.evaluate(async (id) => {
        const g = playback.engine.runs.get(id).g, t = g.ctx.createAnalyser(); g.fxOut.connect(t);
        await new Promise((r) => setTimeout(r, 700)); const v = new Float32Array(2048); t.getFloatTimeDomainData(v);
        return Math.sqrt(v.reduce((a, x) => a + x * x, 0) / v.length);
      }, id);
      const off = await add('audio', { file: tone, duration: 6 }), notch = await add('audio', { file: tone, duration: 6, fxType: 'notch', fxFreq: 440, fxQ: 30 });
      await fire(off); await running(off); await fire(notch); await running(notch);
      const a = await rms(off), b = await rms(notch);
      assert.ok(a > 0.01, `the tone is audible (${a})`); assert.ok(b < a * 0.15, `the notch removes it (${b} vs ${a})`);
      const echo = await add('audio', { file: tone, duration: 6, fxType: 'echo', fxTime: 0.2, fxFeedback: 50, fxMix: 60 });
      await fire(echo); await running(echo); await sleep(300);
      const v = await pb.evaluate((id) => { const g = playback.engine.runs.get(id).g; return [g.fxDelay.delayTime.value, g.fxFb.gain.value, g.fxWet.gain.value]; }, echo);
      assert.ok(Math.abs(v[0] - 0.2) < 0.01 && Math.abs(v[1] - 0.5) < 0.01 && Math.abs(v[2] - 0.6) < 0.01, `echo settings reach the chain (${v})`);
      await ui.evaluate(() => app.pb('hardStop'));
    });
    await check('pause all, stop all, video black, reset cues', async () => {
      const v = await add('video', { file: clip, duration: 8 });
      await fire(v); await running(v); await wait('the picture', () => layer('video', (e) => e.videoWidth === 640));
      await page.keyboard.press('p'); await wait('paused', async () => (await run(v)) === 'paused'); await page.keyboard.press('p'); await running(v, 'resumed');
      await page.keyboard.press('b'); await wait('black', () => pb.evaluate(() => playback.outputs.black === true)); await sleep(200); await page.keyboard.press('b'); await wait('picture', () => pb.evaluate(() => playback.outputs.black === false));
      await ui.evaluate(() => app.pb('hardStop')); await gone(v);
      await wait('marked as played', () => ui.evaluate((v) => app.played.has(v), v)); await ui.evaluate(() => app.menu('reset-cues')); assert.ok(await ui.evaluate(() => !app.played.size));
    });
    await check('crossfade to the next cue', async () => {
      const a = await add('video', { file: clip, duration: 8, start: 6, end: 7.5, continueMode: 'auto-follow', xfadeNext: true, xfadeTime: 0.6 }), b = await add('video', { file: clip, duration: 8 });
      await fire(a); await running(a); await wait('both during the fade', async () => (await run(a)) && (await run(b)), 4000); await gone(a);
    });
    await check('network cue', async () => {
      const s = dgram.createSocket('udp4'), got = []; s.on('message', (m) => got.push(m.toString('latin1'))); await new Promise((r) => s.bind(53999, '127.0.0.1', r));
      await fire(await add('network', { netPort: 53999, netAddress: '/hello', netArgs: '7' })); await wait('the message', () => got.some((m) => /^\/hello/.test(m))); s.close();
    });
    await check('script cue', async () => {
      const w = await add('wait', { duration: 2, number: '77' }), s = await add('script', { scriptCode: 'api.start("77"); api.log("it ran");' });
      await fire(s); await wait('refused while off', async () => /script cues are off/.test(await toasts())); assert.equal(await run(w), '');
      await ui.evaluate(() => sp.scriptSet({ enabled: true })); await fire(s); await wait('it starts cue 77', () => run(w)); await wait('its message', async () => /it ran/.test(await toasts()));
      await ui.evaluate(() => sp.scriptSet({ enabled: false }));
    });
    await check('MIDI cue, MIDI file, timecode out', async () => {
      const sent = () => pb.evaluate(() => window.midiSent), id = await add('midi', { midiPort: 'Test Out', midiB1: 61, midiB2: 90 });
      await fire(id); await wait('note 61', async () => (await sent()).some((b) => b.join() === '144,61,90'));
      const f = await add('midifile', { file: mid, midiPort: 'Test Out' }); await fire(f);
      await wait('note on and off from the file', async () => { const l = (await sent()).map((b) => b.slice(0, 2).join()); return l.includes('144,60') && l.includes('128,60'); });
      const t = await add('timecode', { midiPort: 'Test Out', tcStart: '01:00:00:00' }); await fire(t);
      await wait('timecode quarter frames', async () => (await sent()).filter((b) => b[0] === 0xf1).length > 20); await ui.evaluate(() => app.pb('hardStop'));
    });
    await check('MIDI in starts a cue', async () => {
      const w = await add('wait', { duration: 2, midiTrigOn: true, midiTrigKind: 'noteon', midiTrigB1: '40' });
      await ui.evaluate(async () => { await sp.midiSet({ ...(await sp.midiGet()), enabled: true }); });
      await wait('the port is open', () => pb.evaluate(() => { window.midiIn([0x90, 40, 100]); return playback.engine.runs.size > 0; })); assert.ok(await run(w));
    });
    await check('hotkey and wall clock', async () => {
      const h = await add('wait', { duration: 2, hotkey: 'F6' }); await ui.evaluate(() => document.body.focus()); await page.keyboard.press('F6'); await wait('the hotkey cue', () => run(h));
      const soon = new Date(Date.now() + 2500), p = (n) => String(n).padStart(2, '0');
      const w = await add('wait', { duration: 3, wallClockOn: true, wallClock: `${p(soon.getHours())}:${p(soon.getMinutes())}:${p(soon.getSeconds())}` }); await wait('the clock cue', () => run(w), 5000);
    });

    // ---- pages ----
    await check('cart: square, click, Space, pop-out window', async () => {
      const w = await add('wait', { duration: 3 });
      await ui.evaluate((w) => { app.show.carts[0].buttons[0] = { cueId: w }; app.markDirty(); app.setView('cart', app.show.carts[0].id); app.refreshCarts(true); app.setPage('show', { skipCheck: true }); }, w);
      await ui.locator('.cart-grid > *').first().click(); await wait('the square plays', () => run(w)); await sleep(400);
      await page.keyboard.press('Space'); await gone(w, 'Space stops it');
      const n = ctx.pages().length; await ui.evaluate(() => app.popOutCart(app.show.carts[0].id)); await wait('the cart window', () => ctx.pages().length === n + 1);
      const carts = []; for (const p of ctx.pages()) if (await p.locator('.cart-grid').count().catch(() => 0)) carts.push(p);
      const pop = carts.find((p) => p !== page); assert.doesNotMatch(await pop.title(), /Flashback/);
      await pop.locator('.cart-grid > *').first().click(); await wait('the square plays from there', () => run(w)); await pop.close();
    });
    await check('Show page', async () => {
      const w = await add('wait', { duration: 3 }); await ui.evaluate((w) => { app.pb('setPlayhead', { id: w }); app.setPage('show', { skipCheck: true }); }, w); await sleep(500);
      await page.keyboard.press('Space'); await wait('GO on the Show page', () => run(w)); await page.keyboard.press('Escape'); await gone(w, 'Escape stops it', 3000);
    });
    await check('edit: copy, paste, duplicate, group, ungroup, undo, renumber, find', async () => {
      await add('wait'); await add('memo'); const count = () => ui.evaluate(() => Model.flatten(app.show.cues, true).length);
      await ui.evaluate(() => { app.selection = new Set(app.show.cues.map((c) => c.id)); }); await ui.evaluate(async () => { await app.copy(); app.paste(); }); await wait('4 cues', async () => (await count()) === 4);
      await ui.evaluate(() => app.duplicate()); await wait('6 cues', async () => (await count()) === 6);
      await ui.evaluate(() => app.menu('group')); assert.equal(await ui.evaluate(() => app.show.cues.filter((c) => c.type === 'group').length), 1);
      await ui.evaluate(() => app.undo()); assert.ok(await ui.evaluate(() => app.show.cues.every((c) => !c.children || !c.children.length)), 'the cues left the group'); assert.equal(await count(), 7); await ui.evaluate(() => app.redo());
      await ui.evaluate(() => { app.selection = new Set([app.show.cues.find((c) => c.type === 'group').id]); app.menu('ungroup'); }); assert.equal(await count(), 6);
      await ui.evaluate(() => { app.menu('renumber'); app.openFind(); });
    });
    await check('a toolbar button for every cue type', async () => {
      const types = await ui.evaluate(() => Object.keys(Model.TYPES).filter((t) => !Model.TYPES[t].media && t !== 'image').map((t) => [t, Model.TYPES[t].label]));
      for (const [t, label] of types) { await ui.locator(`#toolbar [title="Add ${label} cue"]`).click(); assert.equal(await ui.evaluate(() => app.show.cues.at(-1).type), t); await ui.evaluate(() => app.selection.clear()); }
      if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
    });
    await check('every cue type opens every inspector tab', async () => {
      const types = await ui.evaluate(() => Object.keys(Model.TYPES)); let tabs = 0;
      for (const t of types) {
        const id = await add(t, { file: { video: clip, audio: tone, image: pic, midifile: mid }[t] || undefined }); await ui.evaluate((id) => app.selectCue(id), id);
        for (const b of await ui.locator('#tabs button:enabled').all()) { await b.click(); tabs++; assert.ok((await ui.locator('#inspector').innerText().catch(() => 'x')).length, `${t}: empty tab`); }
      }
      assert.ok(tabs > 60, `${tabs} tabs`);
    });

    // ---- files ----
    await check('save, versions, restore', async () => {
      await add('wait', { name: 'First' }); await ui.evaluate(() => app.save(true)); await wait('the file', () => fs.existsSync(show));
      await ui.evaluate(() => app.versions.keep('Named')); await ui.evaluate(() => { app.show.cues[0].name = 'Changed'; app.markDirty(); });
      await ui.evaluate(() => app.menu('ver-list')); await ui.getByRole('button', { name: 'Restore' }).first().click(); await wait('the old name', () => ui.evaluate(() => app.show.cues[0] && app.show.cues[0].name === 'First'));
      await ui.evaluate(() => app.save(false));
    });
    await check('templates', async () => {
      await add('wait', { name: 'Walk-in' }); await ui.evaluate(() => { app.selection = new Set([app.show.cues[0].id]); app.menu('tpl-save'); }); await ui.locator('.modal-body input').fill('Opening'); await page.keyboard.press('Enter');
      await wait('kept', async () => /Template "Opening" kept/.test(await toasts())); await ui.evaluate(() => app.menu('tpl-insert')); await ui.getByRole('button', { name: 'Insert' }).first().click(); await wait('2 cues', () => ui.evaluate(() => app.show.cues.length === 2));
    });
    await check('missing media is found again', async () => {
      const id = await add('audio', { file: at('moved/Tone.wav') }); fs.mkdirSync(at('found/deep'), { recursive: true }); fs.copyFileSync(tone, at('found/deep/Tone.wav'));
      await ui.evaluate(() => app.checkMissing()); assert.ok(await ui.evaluate(() => app.missing.size === 1)); await ui.evaluate(() => app.menu('relink')); await wait('relinked', async () => (await cue(id)).file === at('found/deep/Tone.wav'));
    });
    await check('package the show with its media', async () => {
      await add('audio', { file: tone }); await add('image', { file: pic }); await ui.evaluate(() => app.menu('package')); await wait('the message', async () => /Packaged 2 file/.test(await toasts()), 9000);
      const all = fs.readdirSync(at('found'), { recursive: true }).map(String); assert.ok(all.some((f) => /\.stagebay-media$/.test(f)), all.join()); assert.ok(all.some((f) => /Red\.png$/.test(f)));
    });
    await check('pre-show check and playback test', async () => {
      const v = await add('video', { file: clip, duration: 8 }); await ui.evaluate(() => app.menu('preshow')); await wait('the result', async () => /Every media file|Formats|won't play/.test(await ui.locator('.ps-list').innerText()), 9000);
      assert.doesNotMatch(await ui.locator('.ps-list').innerText(), /missing|unavailable/i); await ui.getByRole('button', { name: /Playback test/ }).click(); await wait('fps', async () => /fps shown/.test(await ui.locator('.ps-table').innerText()), 9000); assert.ok(v);
    });
    await check('settings: every tab, export', async () => {
      await ui.evaluate(() => app.openSettings()); const n = await ui.locator('#modal nav button, #modal .tabs button, #modal .mtabs button').count(); assert.ok(n > 3, `${n} tabs`);
      const text = []; for (let i = 0; i < n; i++) { await ui.locator('#modal nav button, #modal .tabs button, #modal .mtabs button').nth(i).click(); text.push(await ui.locator('#modal').innerText()); }
      assert.doesNotMatch(text.join('\n'), /Flashback/); 
      const id = await ui.evaluate(async () => { let id; (function walk(l) { for (const i of l || []) { if (/^Export Settings/.test(i.label)) id = i.id; walk(i.submenu); } })(await sp.menuGet()); return id; });
      await ui.evaluate((id) => sp.menuClick(id), id); await wait('the exported settings', () => /Settings exported/.test(said)); assert.ok(JSON.parse(fs.readFileSync(show)));
    });
    await check('outputs: patterns, identify, corner pin, second output', async () => {
      await ui.evaluate(() => { app.show.settings.outputs.push({ id: 'side', name: 'Side', mode: 'window', displayId: '' }); app.markDirty(); app.menu('open-outputs'); }); await wait('two outputs', () => pb.evaluate(() => playback.outputs.wins.size === 2));
      await ui.evaluate(() => app.menu('identify')); await ui.evaluate(() => app.menu('pattern', 'bars')); await wait('a pattern', () => pb.evaluate(() => Object.values(playback.outputs.patterns).filter(Boolean).length === 2)); await ui.evaluate(() => app.menu('pattern', ''));
      const v = await add('image', { file: pic, output: 'side' }); await fire(v); await running(v);
      await ui.evaluate(() => { app.show.settings.outputs[1].pin = { on: true, pts: [[0.1, 0.1], [0.9, 0], [1, 1], [0, 1]] }; app.markDirty(); app.outputs.applyPin('side'); }); await wait('the corner pin', () => pb.evaluate(() => /matrix3d/.test(playback.outputs.get('side').stage.style.transform)));
      await ui.evaluate(() => app.pb('hardStop')); await gone(v);
      await ui.evaluate(() => { app.menu('close-outputs'); app.show.settings.outputs.pop(); app.markDirty(); });
    });
    await check('menus, help, logs, media tools', async () => {
      const menu = JSON.stringify(await ui.evaluate(() => sp.menuGet())); assert.doesNotMatch(menu, /Flashback/); await ui.evaluate(() => app.menu('help')); assert.doesNotMatch(await ui.locator('#modal').innerText(), /Flashback/);
      await ui.evaluate(() => { app.closeModal(); app.menu('media-tools'); }); await wait('media tools', async () => /H\.264|Convert/i.test(await ui.locator('#modal').innerText())); await ui.evaluate(() => sp.logsOpen()); await wait('the log folder', () => /open |reveal /.test(said));
    });
    await check('sixty cues at speed', async () => {
      await ui.evaluate(() => app.insertCues(Array.from({ length: 60 }, (_, i) => Model.createCue('wait', { number: String(i + 1), duration: 5 })))); const ids = await ui.evaluate(() => app.show.cues.map((c) => c.id));
      await ui.evaluate((ids) => { for (const id of ids) app.pb('fireOrResume', { id }); }, ids); await wait('all run', () => pb.evaluate(() => playback.engine.runs.size === 60)); await page.keyboard.press('Escape'); await wait('all stop', () => pb.evaluate(() => !playback.engine.runs.size), 3000);
    });
  } catch (e) { failed.push(`setup: ${e.message}`); console.log('FAIL', e.message); } finally { await browser.close(); srv.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
  console.log(`${failed.length ? 'FAIL' : 'PASS'}: ${passed} functions, ${failed.length} failed${failed.length ? ` (${failed.join('; ')})` : ''}`);
  process.exit(failed.length ? 1 : 0);
})();
