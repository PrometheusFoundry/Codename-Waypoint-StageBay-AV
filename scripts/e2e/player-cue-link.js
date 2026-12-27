// The Cues page starts media in the player: cue-link.js takes { stagebayMedia: { op, id, cue } } from the page
// around the playback page and plays it. Same set-up as player-functions.js (synthetic media, pretend windows).
//   cargo build -p cablepath-showplayer --examples && node scripts/e2e/player-cue-link.js
'use strict';
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert');
const root = path.join(__dirname, '..', '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'player-link-')), port = 4713;
const at = (n) => path.join(dir, n), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const wait = async (what, fn, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end;) { if (await fn()) return; await sleep(60); } throw new Error(`never happened: ${what}`); };

(async () => {
  const ff = (...a) => execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'lavfi', ...a]);
  const tone = at('Tone.wav'); ff('-i', 'sine=440:d=6', '-ac', '2', tone);
  const srv = spawn(path.join(root, 'target/debug/examples/serve'), [String(port), at('data')], { env: { ...process.env, PICK: tone, SAVE: at('s.stagebay-media'), FOLDER: at('found') } });
  let said = ''; srv.stdout.on('data', (d) => { said += d; });
  const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required', '--site-per-process'] });
  let failed = 0;
  const check = async (name, fn) => { try { await fn(); console.log(`ok    ${name}`); } catch (e) { failed++; console.log(`FAIL  ${name}: ${e.message.split('\n')[0]}`); } };
  try {
    await wait('server', () => /ready/.test(said));
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 950 } });
    const page = await ctx.newPage(), errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await page.goto(`http://stagebay.localhost:${port}/__test/stagebay`);
    const frame = (re) => page.frames().find((f) => re.test(f.url()));
    await wait('the pages', () => frame(/index\.html/) && frame(/playback\.html/));
    const pb = frame(/playback\.html/);
    // What media-server-slot.js does: post to the engine frame from the page around it.
    const send = (msg) => pb.parentFrame().evaluate((m) => { const f = [...document.querySelectorAll('iframe')].find((x) => /playback\.html/.test(x.src) || x.contentWindow === window.frames[1]); const w = f ? f.contentWindow : window.frames[window.frames.length - 1]; w.postMessage({ stagebayMedia: m }, '*'); }, msg);
    const runs = () => pb.evaluate(() => [...playback.engine.runs.keys()]);

    await check('the link script is only in the playback page', async () => {
      assert.ok(await pb.evaluate(() => [...document.scripts].some((s) => /cue-link\.js/.test(s.src))));
      assert.ok(!(await frame(/index\.html/).evaluate(() => [...document.scripts].some((s) => /cue-link\.js/.test(s.src)))));
    });
    await check('an audio cue from the list plays and is replaced, not doubled', async () => {
      const cue = { type: 'audio', props: { file: tone, start: 0, end: 0, loops: 1, volume: -6 } };
      await send({ op: 'run', id: 7, cue });
      await wait('it runs', async () => (await runs()).includes('sb-7'));
      await send({ op: 'run', id: 7, cue });
      await sleep(300);
      assert.equal((await pb.evaluate(() => playback.show.cues.filter((c) => c.id === 'sb-7').length)), 1);
      assert.equal(await pb.evaluate(() => playback.show.cues.find((c) => c.id === 'sb-7').volume), -6);
    });
    await check('an edit of a playing cue reaches it at once, and back to the default too', async () => {
      const base = { type: 'audio', props: { file: tone, start: 0, end: 0, loops: 0, volume: -6 } };
      await send({ op: 'run', id: 8, cue: base });
      await wait('it runs', async () => (await runs()).includes('sb-8'));
      const read = () => pb.evaluate(() => { const c = playback.show.cues.find((x) => x.id === 'sb-8'); return { vol: c.volume, pan: c.pan, run: playback.engine.runs.has('sb-8') }; });
      await send({ op: 'update', id: 8, cue: { type: 'audio', props: { ...base.props, volume: -12, pan: 0.5 } } });
      await wait('the new level', async () => (await read()).vol === -12);
      assert.equal((await read()).pan, 0.5);
      // A setting that returns to its default is not in `props`: it must still be reset.
      await send({ op: 'update', id: 8, cue: { type: 'audio', props: { ...base.props, volume: -12 } } });
      await wait('pan back to the default', async () => (await read()).pan === 0);
      assert.ok((await read()).run, 'the cue went on playing');
      // A cue that is not playing is left alone.
      await send({ op: 'update', id: 99, cue: base });
      assert.equal(await pb.evaluate(() => playback.show.cues.some((c) => c.id === 'sb-99')), false);
    });
    await check('the page can ask for the size of a picture, as it shows', async () => {
      const pic = at('Pic.mp4'); ff('-i', 'testsrc=size=320x180:rate=10:d=1', '-pix_fmt', 'yuv420p', pic);
      const page0 = pb.parentFrame();
      await page0.evaluate(() => { window.__info = []; window.addEventListener('message', (e) => { if (e.data && e.data.stagebayMediaInfo) window.__info.push(e.data.stagebayMediaInfo); }); });
      await send({ op: 'probe', file: pic });
      await send({ op: 'probe', file: at('missing.mp4') });
      await wait('both answers', async () => (await page0.evaluate(() => window.__info.length)) >= 2);
      const got = await page0.evaluate(() => window.__info);
      const one = got.find((g) => g.file === pic), none = got.find((g) => /missing/.test(g.file));
      assert.deepEqual([one.width, one.height], [320, 180]);
      assert.deepEqual([none.width, none.height], [0, 0], 'a file that cannot be measured says 0, not a guess');
    });
    await check('a film with two sound tracks lists both, and track 2 plays from a copy that holds that tone', async () => {
      const film = at('Two.mp4');
      execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc=size=320x180:rate=10:d=2', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=2', '-f', 'lavfi', '-i', 'sine=frequency=1000:duration=2',
        '-map', '0:v', '-map', '1:a', '-map', '2:a', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', film]);
      const page0 = pb.parentFrame();
      await page0.evaluate(() => { window.__tracks = null; window.__note = []; window.addEventListener('message', (e) => { if (e.data && e.data.stagebayMediaInfo && e.data.stagebayMediaInfo.tracks) window.__tracks = e.data.stagebayMediaInfo.tracks; if (e.data && e.data.stagebayMediaNote) window.__note.push(e.data.stagebayMediaNote.text); }); });
      await send({ op: 'probe', file: film });
      await wait('the track list', async () => (await page0.evaluate(() => window.__tracks)));
      assert.equal((await page0.evaluate(() => window.__tracks)).length, 2);
      await send({ op: 'run', id: 21, cue: { type: 'video', props: { file: film, soundTrack: 1 } } });
      await wait('it runs', async () => (await runs()).includes('sb-21'), 20000);
      const played = await pb.evaluate(() => playback.show.cues.find((c) => c.id === 'sb-21').file);
      assert.ok(/StageBay Converted.+-sound2\.mp4$/.test(played), `plays ${played}`);
      const pcm = execFileSync('ffmpeg', ['-loglevel', 'error', '-i', played, '-vn', '-ac', '1', '-ar', '8000', '-f', 's16le', '-'], { maxBuffer: 1 << 26 });
      let cross = 0; for (let i = 2; i < pcm.length; i += 2) if ((pcm.readInt16LE(i) < 0) !== (pcm.readInt16LE(i - 2) < 0)) cross++;
      const hz = cross / 2 / (pcm.length / 2 / 8000);
      assert.ok(hz > 900 && hz < 1100, `the copy holds ${Math.round(hz)} Hz, not the 1000 Hz of track 2`);
      // Track 1 is played as it is, with no copy.
      await send({ op: 'run', id: 22, cue: { type: 'video', props: { file: film } } });
      await wait('it runs', async () => (await runs()).includes('sb-22'));
      assert.equal(await pb.evaluate(() => playback.show.cues.find((c) => c.id === 'sb-22').file), film);
      // A track the film does not have: said, and track 1 plays.
      await send({ op: 'run', id: 23, cue: { type: 'video', props: { file: film, soundTrack: 5 } } });
      await wait('it runs', async () => (await runs()).includes('sb-23'), 20000);
      assert.equal(await pb.evaluate(() => playback.show.cues.find((c) => c.id === 'sb-23').file), film);
      assert.ok((await page0.evaluate(() => window.__note)).some((t) => /track 6 not found/.test(t)));
    });
    await check('the second equaliser raises its band and is flat when off, also when bypassed', async () => {
      const peak = () => pb.evaluate(() => { const r = playback.engine.runs.get('sb-30'); let top = 0; for (let i = 0; i < 12; i++) top = Math.max(top, playback.engine.meter(r) || 0); return top; });
      const settle = async () => { await sleep(500); let top = 0; for (let i = 0; i < 6; i++) { top = Math.max(top, await peak()); await sleep(40); } return top; };
      const base = { file: tone, start: 0, end: 0, loops: 0, volume: 0 };
      await send({ op: 'run', id: 30, cue: { type: 'audio', props: base } });
      await wait('it runs', async () => (await runs()).includes('sb-30'));
      const flat = await settle();
      await send({ op: 'update', id: 30, cue: { type: 'audio', props: { ...base, eq2On: true, eq2MidFreq: 440, eq2Mid: 12 } } });
      const boosted = await settle();
      assert.ok(boosted > flat * 3 && boosted < flat * 5, `boosted ${boosted.toFixed(3)} vs flat ${flat.toFixed(3)} (12 dB is about 4x)`);
      await send({ op: 'update', id: 30, cue: { type: 'audio', props: { ...base, eq2On: true, eq2MidFreq: 440, eq2Mid: 12, afxBypass: true } } });
      const bypassed = await settle();
      assert.ok(Math.abs(bypassed - flat) < flat * 0.15, `bypassed ${bypassed.toFixed(3)} vs flat ${flat.toFixed(3)}`);
      await send({ op: 'stop', id: 30 });
    });
    await check('stop all ends it', async () => {
      await send({ op: 'stopAll' });
      await wait('silence', async () => !(await runs()).length);
    });
    assert.deepEqual(errors, [], 'page errors');
  } finally { await browser.close(); srv.kill(); }
  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
