// Flashback inside StageBay, checked in Chromium (the engine WebView2 uses): import a clip, GO, look at the output
// window, OSC panic, save, output preview, then a frozen operator screen, a frozen and a crashed playback page.
// Synthetic media, pretend windows and dialogs. The three pages have the addresses they have in StageBay.
//   cargo build -p cablepath-showplayer --examples && node scripts/e2e/player-browser.js
// Needs playwright and ffmpeg. WebM, because the test Chromium has no H.264.
'use strict';
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert');
const root = path.join(__dirname, '..', '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'player-'));
const clip = path.join(dir, 'Opener one.webm'), vst = path.join(dir, 'vst'), show = path.join(dir, 'tour.stagebay-media'), patch = path.join(dir, 'patch.json'), port = 4711;
const wait = async (what, fn) => { for (let i = 0; i < 80; i++) { if (await fn()) return; await new Promise((r) => setTimeout(r, 100)); } throw new Error(`never happened: ${what}`); };
const osc = (address) => { const pad = (s) => { const b = Buffer.alloc((s.length & ~3) + 4); b.write(s); return b; }; return Buffer.concat([pad(address), pad(',')]); };

(async () => {
  execFileSync('ffmpeg', ['-loglevel', 'error', '-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=30:d=12', '-f', 'lavfi', '-i', 'sine=440:d=12', '-c:v', 'libvpx', '-c:a', 'libvorbis', clip]);
  fs.mkdirSync(vst); fs.writeFileSync(path.join(vst, 'Half.vst3'), '');
  fs.copyFileSync(path.join(root, 'target/debug/examples/pretend-vsthost'), path.join(vst, 'sp-vsthost')); fs.chmodSync(path.join(vst, 'sp-vsthost'), 0o755);
  const srv = spawn(path.join(root, 'target/debug/examples/serve'), [String(port), path.join(dir, 'data')], { env: { ...process.env, PATCH: patch, PICK: clip, SAVE: show, VST: vst, PLUGINS: vst } });
  let said = ''; srv.stdout.on('data', (d) => { said += d; });
  const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required', '--site-per-process', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--disable-features=ThrottleUnimportantFrameTimers,ThrottleDisplayNoneAndVisibilityHiddenCrossOriginIframes'] });
  try {
    await wait('server', () => /ready/.test(said));
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 950 }, permissions: ['midi', 'midi-sysex', 'microphone'] });
    const page = await ctx.newPage(); page.setDefaultTimeout(5000);
    await ctx.route('**/app.js', async (r) => { await new Promise((d) => setTimeout(d, 1500)); await r.continue(); });
    await page.goto(`http://stagebay.localhost:${port}/__test/stagebay`, { waitUntil: 'commit' });
    const seen = () => page.evaluate(() => [document.querySelector('stagebay-media-slot p').checkVisibility(), document.getElementById('stagebay-media-frame').style.visibility]);
    await wait('the page to say that the player loads', async () => (await seen().catch(() => '')).toString() === 'true,hidden');
    await wait('the player in its place', async () => (await seen()).toString() === 'false,visible');
    await ctx.unroute('**/app.js');
    await wait('operator page', () => page.frames().some((f) => /index\.html/.test(f.url())));
    const ui = page.frames().find((f) => /index\.html/.test(f.url()));
    assert.doesNotMatch(await ui.locator('body').innerText(), /Flashback Player/);
    await ui.getByText('New session').click();
    await page.keyboard.press('Control+i');
    await wait('the cue', async () => /Opener one/.test(await ui.locator('#cueBody').innerText()));
    await ui.locator('#cueBody tr').first().click();
    await page.keyboard.press('Space');
    await wait('an output window', () => ctx.pages().length === 2);
    const playing = () => ctx.pages()[1].evaluate(() => { const v = document.querySelector('video'); return v && !v.paused && v.videoWidth === 640 && v.currentTime > 1; });
    await wait('picture moving', playing);
    await wait('audio level', () => ui.locator('#hdrMeter .hm-fill').evaluate((e) => e.getBoundingClientRect().height > 2));
    assert.match(said, /place out:main/);
    require('dgram').createSocket('udp4').send(osc('/panic'), 53100, '127.0.0.1');
    await wait('OSC panic', async () => /Nothing playing/.test(await ui.locator('#activeList').innerText()));
    // A dropped file: the test stands in for WebView2, which looks the path up.
    await ui.evaluate(() => {
      parent.window.chrome = { webview: { postMessageWithAdditionalObjects: (m) => fetch(`/__test/dropped/${m.replace('stagebay-media-drop:', '')}`) } };
      const dt = new DataTransfer(); dt.items.add(new File(['x'], 'Opener one.webm'));
      const e = new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }); e.stagebayTest = true;
      document.getElementById('cueTable').dispatchEvent(e);
    });
    await wait('the dropped cue', async () => (await ui.locator('#cueBody tr').count()) === 2);
    // FFmpeg: the thumbnail and the waveform of the clip.
    await wait('thumbnail', () => fs.existsSync(path.join(dir, 'data/thumbs')) && fs.readdirSync(path.join(dir, 'data/thumbs')).some((f) => /\w{8}\.jpg$/.test(f)));
    await wait('waveform', () => fs.existsSync(path.join(dir, 'data/peaks')) && fs.readdirSync(path.join(dir, 'data/peaks')).some((f) => /"ffmpeg"/.test(fs.readFileSync(path.join(dir, 'data/peaks', f), 'utf8'))));
    await page.keyboard.press('Control+s');
    await wait('the saved show', () => fs.existsSync(show));
    assert.equal(JSON.parse(fs.readFileSync(show)).cues.length, 2);

    const engine = () => page.frames().find((f) => /playback\.html/.test(f.url()));
    // The preview: the pretend host's red picture must reach the operator screen.
    await ui.locator('#cueBody tr').first().click();
    await page.keyboard.press('Space');
    await wait('the cue again', playing);
    // Scaling: sharp keeps enlarged pixels square, smooth (the default) leaves the browser's own filter.
    const scaling = await engine().evaluate(() => {
      const eng = playback.engine, run = [...eng.runs.values()].find((r) => r.el && r.cue.type !== 'text');
      if (!run) return null;
      const read = () => run.el.style.imageRendering;
      const before = read();
      run.cue.scaling = 'sharp'; eng.applyDisplay(run); const sharp = read();
      run.cue.scaling = 'smooth'; eng.applyDisplay(run); const smooth = read();
      return { before, sharp, smooth };
    });
    const anchor = await engine().evaluate(() => {
      const eng = playback.engine, run = [...eng.runs.values()].find((r) => r.el && r.cue.type !== 'text');
      const read = () => run.layer.style.transformOrigin;
      const before = read();
      run.cue.anchorX = 100; run.cue.anchorY = 100; eng.applyDisplay(run); const corner = read();
      run.cue.anchorX = 0; run.cue.anchorY = 0; eng.applyDisplay(run); const centre = read();
      return { before, corner, centre };
    });
    assert.strictEqual(anchor.corner, '100% 0%', 'the anchor point does not move the turning point');
    const tilt = await engine().evaluate(() => {
      const eng = playback.engine, run = [...eng.runs.values()].find((r) => r.el && r.cue.type !== 'text');
      const read = () => run.layer.style.transform;
      const flat = read();
      run.cue.rotationX = 40; run.cue.rotationY = -25; eng.applyDisplay(run); const tipped = read();
      run.cue.rotationX = 0; run.cue.rotationY = 0; eng.applyDisplay(run); const back = read();
      return { flat, tipped, back };
    });
    assert.ok(/perspective\(.*rotateX\(40deg\) rotateY\(-25deg\)/.test(tilt.tipped), 'rotation X and Y do not reach the picture');
    assert.ok(!/rotateX|perspective/.test(tilt.flat) && !/rotateX|perspective/.test(tilt.back), 'a flat picture should have no 3D transform');
    assert.strictEqual(anchor.centre, '50% 50%', 'the anchor point does not return to the centre');
    assert.ok(scaling, 'no picture was running to check the scaling on');
    assert.deepStrictEqual(scaling, { before: '', sharp: 'pixelated', smooth: '' }, 'the scaling choice does not reach the picture');

    await ui.evaluate(() => app.preview.toggle());
    await wait('preview picture', () => ui.evaluate(() => {
      const v = document.querySelector('#previewBox video'); if (!v || !v.videoWidth) return false;
      const c = document.createElement('canvas'); c.width = c.height = 1; const x = c.getContext('2d'); x.drawImage(v, 0, 0, 1, 1);
      return x.getImageData(0, 0, 1, 1).data[0] > 150;
    }));
    await ui.evaluate(() => app.preview.toggle());

    // What opening a show does: close every output and open it again in one go. The new window must live.
    await engine().evaluate(() => { playback.outputs.closeAll(); playback.outputs.openAll(); });
    await new Promise((r) => setTimeout(r, 1000));
    assert.ok(await engine().evaluate(() => { const o = playback.outputs.wins.get('main'); return !!o && !o.win.closed; }), 'the reopened output is gone');
    assert.match(said, /close out:main\nexpect out:main/);
    // Fixed output resolution: a 1920x1080 canvas scaled into the window, centred; auto puts it all back.
    const geo = await engine().evaluate(() => {
      const out = playback.outputs, o = out.wins.get('main'), r = () => { const b = o.scaler.getBoundingClientRect(); return [o.scaler.style.width, Math.round(b.width), Math.round(b.height), o.win.innerWidth, o.win.innerHeight]; };
      out.def('main').res = '1920x1080'; out.applyRes('main'); const fixed = r(), size = out.size('main');
      out.def('main').res = ''; out.applyRes('main'); const auto = r();
      return { fixed, size, auto };
    });
    assert.strictEqual(geo.fixed[0], '1920px'); assert.deepStrictEqual(geo.size, [1920, 1080]);
    assert.ok(Math.abs(geo.fixed[1] / geo.fixed[2] - 16 / 9) < 0.02 && geo.fixed[1] <= geo.fixed[3] + 1 && geo.fixed[2] <= geo.fixed[4] + 1, 'the 1080p canvas is not scaled into the window');
    assert.strictEqual(geo.auto[0], ''); assert.deepStrictEqual(geo.auto.slice(1, 3), geo.auto.slice(3), 'auto no longer fills the window');

    // Both pages must mean the same sound output by the same id.
    const ids = (f) => f.evaluate(async () => (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'audiooutput' && d.label).map((d) => d.deviceId).sort().join());
    await wait('named sound outputs on the operator screen', async () => (await ids(ui)).length > 10);
    assert.equal(await ids(ui), await ids(engine()));

    // A plug-in on the cue, in a pretend helper that halves the sound.
    await engine().evaluate(() => playback.engine.stopAll && playback.engine.stopAll());
    const cue = await ui.evaluate(async () => {
      await app.vst.refreshStatus(); await app.vst.rescan();
      const c = app.show.cues[0]; c.vst = c.vst || { bypass: false, slots: [] };
      await app.vst.addPlugin(c, app.vst.plugins[0]); return c.id;
    });
    // First as requests to the host, as when the sound link does not open; then over the link, without any.
    let requests = 0; ctx.on('request', (r) => { if (/__vst\?/.test(r.url())) requests++; });
    await engine().evaluate(() => { const real = fetch; window.fetch = (u, o) => (!window.linked && /vst:link/.test(u) ? Promise.reject(new Error('test')) : real(u, o)); });
    for (const linked of [false, true]) {
      if (linked) {
        await engine().evaluate(() => { window.linked = true; playback.engine.stopAll(); });
        await wait('the cue at an end', () => engine().evaluate(() => !playback.engine.runs.size));
        await new Promise((r) => setTimeout(r, 600)); requests = 0;
      }
      await ui.locator('#cueBody tr').first().click();
      await page.keyboard.press('Space');
      await wait('the plug-in in the sound path', () => engine().evaluate((id) => [...playback.engine.runs.values()].some((r) => r.cue.id === id && r.vst), cue));
      await new Promise((r) => setTimeout(r, 500));
      const vstSound = await engine().evaluate(async (id) => {
        const r = [...playback.engine.runs.values()].find((x) => x.cue.id === id && x.vst), ctx = r.g.ctx;
        const tap = (n) => { const a = ctx.createAnalyser(); a.fftSize = 8192; n.connect(a); return a; }, a = tap(r.g.makeup), b = tap(r.vst.node);
        let breaks = 0; r.vst.node.port.onmessage = (e) => { if (e.data.type === 'underrun') breaks++; };
        await new Promise((d) => setTimeout(d, 3000));
        const rms = (x) => { const v = new Float32Array(8192); x.getFloatTimeDomainData(v); return Math.sqrt(v.reduce((s, y) => s + y * y, 0) / v.length); };
        return { ratio: rms(b) / rms(a), in: rms(a), out: rms(b), state: ctx.state, breaks };
      }, cue);
      assert.ok(Math.abs(vstSound.ratio - 0.5) < 0.03, `the plug-in's sound is wrong: linked ${linked} ${JSON.stringify(vstSound)}`);
      assert.equal(vstSound.breaks, 0, 'breaks in the sound');
      assert.equal(requests === 0, linked, `${requests} sound requests`);
    }
    await ui.evaluate(() => sp.vstCmd({ cmd: 'crash' }));
    await wait('dry sound after the helper crashed', () => engine().evaluate((id) => [...playback.engine.runs.values()].some((r) => r.cue.id === id && !r.vst), cue));

    // Light cues name the lamps of the StageBay project; the show's own patch goes first.
    const wire = require('dgram').createSocket('udp4'); const sent = {}; wire.on('message', (m) => { sent[m[14]] = [...m.subarray(18)]; });
    await new Promise((r) => wire.bind(6454, '127.0.0.1', r));
    const lamp = (name, universe, address) => ({ id: name, name, protocol: 'artnet', universe, host: '127.0.0.1', address, attrs: ['Red', 'Green'] });
    fs.writeFileSync(patch, JSON.stringify([lamp('Front Wash', 3, 2), lamp('Haze', 3, 9)]));
    await wait('the project patch', () => engine().evaluate(() => !LightPatch.resolve('Haze=1', [], {}).error));
    const light = async (channels) => {
      await ui.evaluate(() => app.addCue('light'));
      await ui.locator('#tabs button', { hasText: 'Light' }).click();
      await ui.locator('textarea[placeholder^="1=255"]').fill(channels);
      await ui.locator('textarea[placeholder^="1=255"]').blur();
      await ui.locator('#cueBody tr.sel').first().click();
      await new Promise((r) => setTimeout(r, 600)); // a second GO too soon is ignored
      await page.keyboard.press('Space');
    };
    await light('"front wash".green=full');
    await wait('light from the project patch', () => sent[3] && sent[3][2] === 255 && !sent[3][1]);
    await ui.evaluate((l) => { app.show.settings.lightPatch = [l]; app.markDirty(); }, lamp('Front Wash', 5, 1));
    await light('"Front Wash"=50% Haze=full');
    await wait("light from the show's own patch", () => sent[5] && sent[5][0] === 128);
    await wait('and the project lamp beside it', () => sent[3][8] === 255);
    await ui.evaluate(() => app.lightUi.openPatch());
    const text = await ui.locator('.mbody.lightpatch').innerText();
    assert.match(text, /From the open StageBay project/); assert.match(text, /this show uses its own/); assert.match(text, /another fixture with this name/);
    if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
    await ui.evaluate(() => { app.closeModal(); app.lightUi.openDash(); });
    await wait('both patches on the dashboard', async () => /Art-Net 3[\s\S]*Haze[\s\S]*Art-Net 5/.test(await ui.locator('.mbody.lightdash').innerText()));
    await ui.evaluate(() => app.closeModal());
    wire.close();

    // A frozen operator screen must not hold up the show: the playback page's timers keep their pace, on any page of StageBay.
    const pace = (hidden) => page.evaluate((h) => { document.getElementById('stagebay-media-frame').style.visibility = h ? 'hidden' : 'visible'; }, hidden)
      .then(() => engine().evaluate(() => new Promise((done) => { let last = performance.now(), worst = 0, n = 0; const t = setInterval(() => { const now = performance.now(); worst = Math.max(worst, now - last); last = now; if (++n === 60) { clearInterval(t); done(worst); } }, 33); })));
    const hang = ui.evaluate(() => { const t = Date.now(); while (Date.now() - t < 3000); });
    const worst = await pace(true); await hang; await pace(false);
    assert.ok(worst < 400, `playback stood still for ${Math.round(worst)} ms while the operator screen hung`);

    // A frozen playback page is reported; a crashed one comes back with its output, and the covers go.
    engine().evaluate(() => { const t = Date.now(); while (Date.now() - t < 5000); }).catch(() => {});
    await wait('the frozen warning', async () => /not answering/.test(await ui.locator('body').innerText()));
    await wait('the warning gone', async () => !/not answering/.test(await ui.locator('body').innerText()));
    const before = engine();
    const cdp = await ctx.newCDPSession(before); cdp.send('Page.crash').catch(() => {});
    const gone = await Promise.race([before.evaluate(() => 'alive').catch(() => 'gone'), new Promise((r) => setTimeout(r, 1000, 'gone'))]);
    assert.equal(gone, 'gone'); assert.equal(await ui.evaluate(() => 'alive'), 'alive');
    await fetch(`http://127.0.0.1:${port}/__test/lost/pb`);
    await wait('covers, then a reload', () => /cover Crash 1[\s\S]*reload Playback/.test(said));
    await page.evaluate(() => stagebayPlayerReload('pb'));
    await wait('a new playback page', () => engine() && engine() !== before);
    await wait('the operator told', async () => /Playback window restarted/.test(await ui.locator('body').innerText()));
    await wait('covers lifted', () => /cover Crash 0/.test(said));
    await ui.locator('#cueBody tr').first().click();
    await page.keyboard.press('Space');
    await wait('GO after the crash', async () => /Opener one/.test(await ui.locator('#activeList').innerText()));

    // The operator screen crashes: the running cue goes on and the new screen picks it up.
    await fetch(`http://127.0.0.1:${port}/__test/lost/ui`);
    await page.evaluate(() => stagebayPlayerReload('ui'));
    const screen = () => page.frames().find((f) => /index\.html/.test(f.url()) && f !== ui);
    await wait('the running cue in the new screen', async () => screen() && /Opener one/.test(await screen().locator('#activeList').innerText().catch(() => '')));
    await wait('its file name', () => screen().evaluate((f) => app.file === f && document.getElementById('tbTitle').innerText.includes(f.split('/').pop()), show));
    // A show double-clicked in the file manager.
    const other = path.join(dir, 'Old.showplayer'); fs.writeFileSync(other, JSON.stringify({ ...JSON.parse(fs.readFileSync(show)), name: 'Old' }));
    await screen().evaluate(() => app.save(false));
    await fetch(`http://127.0.0.1:${port}/__test/open/${encodeURIComponent(other)}`);
    await wait('the double-clicked show', () => screen().evaluate(() => app.show.name === 'Old' && /Old\.showplayer/.test(document.getElementById('tbTitle').innerText)));
    console.log(`PASS: import, GO, picture, sound level, OSC panic, dropped file, thumbnail, FFmpeg waveform, save, preview, one list of sound outputs, outputs closed and reopened at once, plug-in sound without a break, helper crash, light cues on both patches, playback at pace beside a hung screen (worst ${Math.round(worst)} ms), freeze warning, playback crash, screen crash, show opened by double-click`);
  } finally { await browser.close(); srv.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
  process.exit(0);
})().catch((e) => { console.error('FAIL', e.message); process.exit(1); });
