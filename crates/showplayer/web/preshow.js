// Pre-show check: an optional health check before running a show on this computer.
// Offered when you go to the SHOW page (one click / Enter skips it), and in Show › Pre-show Check.
// Instant checks: missing media, formats, outputs, audio devices, VST plug-ins, leftover test patterns.
// Playback test (optional): plays a few seconds of every video file on THIS machine and counts
// dropped frames, so a file this PC can't keep up with is found before the audience is in.
(function () {
  const M = Model;
  const h = (tag, props = {}, ...kids) => {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (v == null) continue;
      if (k === 'class') el.className = v;
      else if (k === 'style') el.setAttribute('style', v);
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else if (k in el && typeof v !== 'string') el[k] = v;
      else el.setAttribute(k, v);
    }
    for (const kid of kids.flat()) if (kid != null) el.append(kid);
    return el;
  };
  const TEST_SECONDS = 3;

  class PreShow {
    constructor(app) { this.app = app; this.results = new Map(); } // file -> playback result

    // Asked on the way to the SHOW page. Default (Enter / first button) goes straight to the show.
    offer(goShow) {
      const app = this.app;
      const dont = h('input', { type: 'checkbox' });
      const go = h('button', { class: 'start-btn', onclick: () => { if (dont.checked) { app.show.settings.preshowPrompt = false; app.markDirty(); } app.closeModal(); goShow(); } },
        h('span', { class: 'start-ico' }, Icon('start', 22)), h('span', { class: 'start-txt' }, h('b', {}, 'Go to the Show page'), h('small', {}, 'Skip the check (Enter)')));
      const chk = h('button', { class: 'start-btn', onclick: () => { if (dont.checked) { app.show.settings.preshowPrompt = false; app.markDirty(); } this.open(goShow); } },
        h('span', { class: 'start-ico' }, Icon('check', 22)), h('span', { class: 'start-txt' }, h('b', {}, 'Run the pre-show check first'), h('small', {}, 'Media, formats, outputs, audio devices, plug-ins — plus an optional playback test on this computer')));
      const body = h('div', { class: 'mbody start' }, go, chk,
        h('label', { class: 'inl dim', style: 'margin-top:6px' }, dont, ' Don\'t ask again for this show (Show › Pre-show Check is always there)'));
      app.openModal('Ready for the show?', body);
      setTimeout(() => go.focus(), 0);
      go.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go.click(); } });
    }

    // ---------- instant checks ----------
    async gather() {
      const app = this.app, s = app.show.settings, rows = [];
      const add = (level, area, text, action) => rows.push({ level, area, text, action });
      const cues = []; M.walk(app.show.cues, c => cues.push(c));
      // Cues themselves: targets, ports, hosts, duplicate numbers and hotkeys, triggers that cannot fire
      {
        const midiOn = !!(app.midiPorts && app.midiPorts.on), scr = await sp.scriptGet().catch(() => null), found = CueCheck.check(app.show, { scriptsOn: scr ? scr.enabled : undefined, missing: app.missing, midiOn: app.link ? midiOn : undefined, midiOutputs: app.midiPorts ? app.midiPorts.outputs : null });
        if (!found.length) add('ok', 'Cues', 'No problems found in the cues themselves');
        for (const r of found) add(r.level === 'bad' ? 'bad' : r.level === 'warn' ? 'warn' : 'info', 'Cues', r.text, ['Select', () => { app.closeModal(); app.selectCue(r.id); }]);
      }
      // Lighting patch (stage 9d): only when the show has one
      if (window.LightPatch && (s.lightPatch || []).length) {
        const probs = window.LightPatch.validate(s.lightPatch);
        if (!probs.length) add('ok', 'Lighting', `Patch of ${s.lightPatch.length} fixture(s) is consistent`);
        for (const p of probs) add(p.level === 'bad' ? 'bad' : 'warn', 'Lighting', p.text);
      }
      // Media files
      await app.checkMissing();
      if (app.missing.size) add('bad', 'Media', `${app.missing.size} file(s) missing: ${cues.filter(c => app.missing.has(c.id)).slice(0, 4).map(c => c.name).join(', ')}${app.missing.size > 4 ? '…' : ''}`,
        ['Relink…', () => app.relinkMissing().then(() => this.refresh())]);
      else add('ok', 'Media', `All ${cues.filter(c => c.file).length} media file(s) found`);
      // Formats
      const media = app.media.mediaCues().filter(c => !app.missing.has(c.id));
      let unsupported = 0, pendingAlpha = 0, converting = 0, sr = 0;
      if (app.media.available) {
        for (const c of media) {
          const as = app.media.assess(c, await app.media.probe(c.file));
          if (app.media.progress.has(c.id)) converting++;
          else if (as.alphaPending) pendingAlpha++;
          else if (!as.ok && !as.unreadable) unsupported++;
          if (as.sr) sr++;
        }
        if (converting) add('warn', 'Formats', `${converting} file(s) still converting`);
        if (pendingAlpha) add('warn', 'Formats', `${pendingAlpha} file(s) with transparency waiting for Keep / Flatten`, ['Media Tools…', () => app.media.open()]);
        if (unsupported) add('bad', 'Formats', `${unsupported} file(s) won't play reliably here (codec, interlaced, HDR or variable frame rate)`, ['Media Tools…', () => app.media.open()]);
        if (sr) add('info', 'Formats', `${sr} file(s) at another sample rate (they're resampled live; Media Tools can conform them)`);
        if (!converting && !pendingAlpha && !unsupported) add('ok', 'Formats', 'Every media file plays natively');
      } else add('warn', 'Formats', 'FFmpeg missing — formats not checked');
      // Outputs
      const displays = await sp.listDisplays();
      const used = new Set(cues.filter(c => ['video', 'image', 'text', 'timer'].includes(c.type)).map(c => c.output));
      for (const o of s.outputs) {
        const inUse = used.has(o.id) || (s.outputs[0] === o && cues.some(c => ['video', 'image', 'text', 'timer'].includes(c.type) && !s.outputs.some(x => x.id === c.output)));
        const disp = displays.find(d => d.id === o.displayId);
        if (o.mode === 'fullscreen' && o.displayId && !disp) add('bad', 'Outputs', `${o.name}: its display isn't connected — it would open on the primary screen`, ['Settings…', () => app.openSettings('outputs')]);
        else if (inUse && !app.outputs.isOpen(o.id)) add('warn', 'Outputs', `${o.name} is closed — it opens on the first cue (a moment late). Open it now?`, ['Open', () => { app.outputs.ensure(o.id); this.refresh(); }]);
        else add('ok', 'Outputs', `${o.name}: ${o.mode === 'fullscreen' ? `fullscreen on ${disp ? `${disp.label} ${disp.bounds.width}×${disp.bounds.height}` : 'primary display'}` : 'window'}${app.outputs.isOpen(o.id) ? ' · open' : ''}${o.pin && o.pin.on ? ' · corner pin on' : ''}`);
      }
      if (app.outputs.anyPattern()) add('bad', 'Outputs', 'A test pattern is still on', ['Turn off', () => { app.outputs.setPatternAll(''); this.refresh(); }]);
      if (app.outputs.pinEditing) add('warn', 'Outputs', 'Corner-pin editing is still on', ['Done', () => { app.outputs.editPin(app.outputs.pinEditing, false); this.refresh(); }]);
      if (app.outputs.black) add('warn', 'Outputs', 'VIDEO BLACK is on', ['Restore picture', () => { app.outputs.setBlack(false); this.refresh(); }]);
      // Audio devices
      await app.refreshDevices();
      const ids = new Set(app.audioDevices.map(d => d.deviceId));
      const needDev = new Set([s.defaultDevice, ...cues.filter(c => c.device).map(c => c.device)].filter(Boolean));
      const goneDev = [...needDev].filter(d => !ids.has(d));
      if (goneDev.length) add('bad', 'Audio', `${goneDev.length} audio device(s) used by this show aren't connected — those cues play on the system default`, ['Settings…', () => app.openSettings('audio')]);
      else add('ok', 'Audio', `${needDev.size ? `${needDev.size} assigned device(s) connected` : 'Everything plays on the system default device'} · ${s.sampleRate / 1000} kHz`);
      // VST
      const vcues = cues.filter(c => c.vst && c.vst.slots && c.vst.slots.length);
      if (vcues.length) {
        const slots = vcues.flatMap(c => c.vst.slots.map(sl => [c, sl]));
        const bad = slots.filter(([c, sl]) => { const st = app.vst.loaded.get(app.vst.key(c, sl)); return st && !st.ok; });
        if (!app.vst.status.available) add('bad', 'VST3', `${slots.length} plug-in(s) in this show, but the VST host is unavailable (${app.vst.status.reason})`);
        else if (bad.length) add('bad', 'VST3', `${bad.length} plug-in(s) failed to load: ${bad.slice(0, 3).map(([, sl]) => sl.name).join(', ')}`);
        else add('ok', 'VST3', `${slots.length} plug-in(s) on ${vcues.length} cue(s)`);
      }
      // Computer
      add(s.preventSleep !== false ? 'ok' : 'warn', 'Computer', s.preventSleep !== false ? 'Display sleep / screensaver blocked on the Show page' : 'Display may sleep during the show (Settings › General › Keep display awake)');
      return rows;
    }

    async open(goShow) {
      const app = this.app;
      this.goShow = goShow || (() => app.setPage('show', { skipCheck: true }));
      this.list = h('div', { class: 'ps-list' }, h('div', { class: 'dim' }, 'Checking…'));
      this.pbox = h('div', { class: 'ps-play' });
      const vids = this.videoFiles();
      this.testBtn = h('button', { class: 'sbtn', disabled: !vids.length, onclick: () => this.playbackTest() }, vids.length ? `Playback test (${vids.length} video file${vids.length > 1 ? 's' : ''}, ≈${Math.ceil(vids.length * (TEST_SECONDS + 0.5))} s)` : 'No video to test');
      const body = h('div', { class: 'mbody preshow' }, this.list,
        h('div', { class: 'ps-test' }, h('div', { class: 'ps-test-head' }, this.testBtn,
          h('span', { class: 'dim' }, 'Plays a few seconds of each video here (muted, in this window) and counts dropped frames.')), this.pbox),
        h('div', { class: 'ps-foot' },
          h('button', { class: 'sbtn', onclick: () => this.refresh() }, Icon.label('refresh', 'Check again')),
          h('span', { class: 'grow' }),
          h('button', { class: 'pbtn', onclick: () => { this.stopTest(); app.closeModal(); this.goShow(); } }, 'Go to the Show page')));
      app.openModal('Pre-show check', body);
      this.renderResults();
      await this.refresh();
    }
    async refresh() {
      if (!this.list || !this.list.isConnected) return;
      const rows = await this.gather();
      this.list.innerHTML = '';
      const icon = { ok: '✔', warn: '⚠', bad: '✖', info: 'ℹ' };
      for (const r of rows) {
        this.list.append(h('div', { class: 'ps-row ' + r.level }, h('span', { class: 'ps-ico' }, icon[r.level]), h('span', { class: 'ps-area' }, r.area), h('span', { class: 'ps-txt', title: r.text }, r.text),
          r.action ? h('button', { class: 'btn', onclick: r.action[1] }, r.action[0]) : h('span')));
      }
      const bad = rows.filter(r => r.level === 'bad').length, warn = rows.filter(r => r.level === 'warn').length;
      this.list.prepend(h('div', { class: 'ps-sum ' + (bad ? 'bad' : warn ? 'warn' : 'ok') }, bad ? `${bad} problem(s) to fix` : warn ? `Ready — ${warn} thing(s) to look at` : 'All good — ready for the show'));
    }

    // ---------- playback test ----------
    videoFiles() {
      const seen = new Map();
      for (const c of this.app.media.mediaCues()) if (c.type === 'video' && !this.app.missing.has(c.id) && !seen.has(c.file)) seen.set(c.file, c);
      return [...seen.values()];
    }
    stopTest() { this.cancel = true; if (this.testEl) { this.testEl.pause(); this.testEl.removeAttribute('src'); this.testEl.load(); } }
    async playbackTest() {
      const vids = this.videoFiles();
      this.cancel = false;
      this.testBtn.disabled = true;
      const el = this.testEl = h('video', { muted: true, playsInline: true, preload: 'auto', class: 'ps-video' });
      el.muted = true;
      const status = h('div', { class: 'dim' });
      this.pbox.innerHTML = ''; this.pbox.append(el, h('div', { class: 'ps-res' }, status, this.resTable = h('div', { class: 'ps-table' })));
      this.renderResults();
      for (const c of vids) {
        if (this.cancel || !el.isConnected) break;
        status.textContent = `Testing ${c.name}…`;
        this.results.set(c.file, await this.testOne(el, c));
        this.renderResults();
      }
      status.textContent = this.cancel ? 'Stopped.' : 'Done.';
      this.stopTest();
      this.testBtn.disabled = false;
    }
    testOne(el, c) {
      return new Promise((resolve) => {
        const info = this.app.media.info.get(c.file);
        const fps = (info && info.video && info.video.fps) || 30;
        const desc = info && info.video ? `${info.video.codec.toUpperCase()} ${info.video.width}×${info.video.height} ${Math.round(fps * 100) / 100}fps` : '';
        let t0 = 0, q0 = null, timer = null, done = false;
        const finish = (r) => { if (done) return; done = true; clearTimeout(timer); el.onerror = null; el.onplaying = null; el.pause(); resolve({ ...r, name: c.name, desc, cue: c, height: info && info.video ? info.video.height : 0 }); };
        el.onerror = () => finish({ level: 'bad', text: 'Could not play' });
        // Short files: test only as long as the file (or its in/out section) lasts.
        const dur = info && info.duration ? info.duration : c.duration || TEST_SECONDS + 1;
        const segEnd = c.end > 0 && c.end < dur ? c.end : dur;
        const secs = Math.max(0.5, Math.min(TEST_SECONDS, (segEnd - (c.start || 0)) / (c.rate || 1) - 0.2));
        el.onplaying = () => {
          if (t0) return;
          t0 = performance.now(); q0 = el.getVideoPlaybackQuality();
          timer = setTimeout(() => {
            const q = el.getVideoPlaybackQuality(), secs = (performance.now() - t0) / 1000;
            const total = q.totalVideoFrames - q0.totalVideoFrames, dropped = q.droppedVideoFrames - q0.droppedVideoFrames;
            const expected = Math.max(1, Math.round(secs * fps * (c.rate || 1)));
            const pct = dropped / Math.max(1, total) * 100;
            const shown = (total - dropped) / secs;
            const level = pct > 5 || total < expected * 0.8 ? 'bad' : pct > 0.5 ? 'warn' : 'ok';
            finish({ level, text: `${dropped} dropped of ${total} (${pct.toFixed(1)} %) · ${shown.toFixed(1)} fps shown` });
          }, secs * 1000);
        };
        setTimeout(() => { if (!t0) finish({ level: 'bad', text: 'Did not start within 8 s' }); }, 8000);
        el.src = M.fileUrl(c.file);
        el.currentTime = c.start || 0;
        el.playbackRate = c.rate || 1;
        el.play().catch(e => finish({ level: 'bad', text: e.message }));
      });
    }
    renderResults() {
      const t = this.resTable; if (!t) return;
      t.innerHTML = '';
      for (const r of this.results.values()) {
        const lighter = r.level !== 'ok' && r.height > 1080 && this.app.media.available;
        t.append(h('div', { class: 'ps-row ' + r.level }, h('span', { class: 'ps-ico' }, { ok: '✔', warn: '⚠', bad: '✖' }[r.level]),
          h('span', { class: 'ps-txt', title: `${r.name} — ${r.desc}` }, `${r.name} · ${r.desc}`), h('span', { class: 'ps-txt' }, r.text),
          lighter ? h('button', { class: 'btn', title: 'Convert a 1080p H.264 copy (the cue is relinked to it; the original is kept)', onclick: (e) => { e.target.disabled = true; this.app.media.enqueue(r.cue, false, true); this.app.toast(`Making a lighter 1080p copy of ${r.name}…`); } }, 'Make 1080p copy') : h('span')));
      }
    }
  }

  window.PreShow = PreShow;
})();
