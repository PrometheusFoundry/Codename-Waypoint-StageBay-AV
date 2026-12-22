// Flashback inside StageBay, checked in Chromium (the engine WebView2 uses): import a clip, GO, look at the output
// window, OSC panic, save. Synthetic media, pretend windows and dialogs.
//   cargo build -p cablepath-showplayer --example serve && node scripts/e2e/player-browser.js
// Needs playwright and ffmpeg. WebM, because the test Chromium has no H.264.
'use strict';
const { chromium } = require('playwright');
const { spawn, execFileSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert');
const root = path.join(__dirname, '..', '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'player-'));
const clip = path.join(dir, 'Opener one.webm'), show = path.join(dir, 'tour.showplayer'), port = 4711;
const wait = async (what, fn) => { for (let i = 0; i < 80; i++) { if (await fn()) return; await new Promise((r) => setTimeout(r, 100)); } throw new Error(`never happened: ${what}`); };
const osc = (address) => { const pad = (s) => { const b = Buffer.alloc((s.length & ~3) + 4); b.write(s); return b; }; return Buffer.concat([pad(address), pad(',')]); };

(async () => {
  execFileSync('ffmpeg', ['-loglevel', 'error', '-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=30:d=12', '-f', 'lavfi', '-i', 'sine=440:d=12', '-c:v', 'libvpx', '-c:a', 'libvorbis', clip]);
  const srv = spawn(path.join(root, 'target/debug/examples/serve'), [String(port), path.join(dir, 'data')], { env: { ...process.env, PICK: clip, SAVE: show } });
  let said = ''; srv.stdout.on('data', (d) => { said += d; });
  const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required'] });
  try {
    await wait('server', () => /ready/.test(said));
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 950 }, permissions: ['midi', 'midi-sysex'] });
    const page = await ctx.newPage(); page.setDefaultTimeout(5000);
    await page.goto(`http://127.0.0.1:${port}/`);
    await wait('operator page', () => page.frames().some((f) => /index\.html/.test(f.url())));
    const ui = page.frames().find((f) => /index\.html/.test(f.url()));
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
    // A dropped file: the test stands in for StageBay's window, which looks the path up.
    await page.evaluate(() => addEventListener('message', (e) => { if (e.data.stagebayDrop) fetch(`/__test/dropped/${e.data.stagebayDrop}`); }));
    await ui.evaluate(() => {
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
    console.log('PASS: import, GO, picture, sound level, OSC panic, dropped file, thumbnail, FFmpeg waveform, save');
  } finally { await browser.close(); srv.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
  process.exit(0);
})().catch((e) => { console.error('FAIL', e.message); process.exit(1); });
