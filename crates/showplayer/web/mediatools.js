// Media Tools: checks every media file against what the playback engine (Chromium) can decode,
// converts what it can't (automatically on import), and conforms audio to the show sample rate.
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
  const SHAPES = { keep: 'Keep original shape', pad: 'Black bars', crop: 'Fill (crop edges)', stretch: 'Stretch' };
  const ratioName = (r) => {
    const known = [[16 / 9, '16:9'], [4 / 3, '4:3'], [1.85, '1.85:1'], [2.39, '2.39:1'], [1, '1:1'], [9 / 16, '9:16 portrait'], [3 / 4, '3:4'], [3 / 2, '3:2'], [21 / 9, '21:9']];
    const k = known.find(([v]) => Math.abs(v - r) / v < 0.03);
    return k ? k[1] : `${r.toFixed(2)}:1`;
  };
  // The picture as it's seen: non-square pixels resolved, phone rotation applied.
  const dispSize = (v) => { if (!v) return {}; const w = v.width * (v.sar || 1), h = v.height; return v.rotation ? { dispW: h, dispH: w } : { dispW: w, dispH: h }; };
  const dirOf = (p) => p.replace(/[\\/][^\\/]*$/, '');
  const baseOf = (p) => p.split(/[\\/]/).pop().replace(/\.[^.]+$/, '');

  // Still pictures the browser engine cannot show.
  const STILLS = /\.(tiff?|tga|psd|jp2|dpx|exr|hei[cf])$/i;

  class MediaTools {
    constructor(app) {
      this.app = app;
      this.info = new Map();      // file -> probe result
      this.progress = new Map();  // cue id -> 0..1 while converting
      this.queue = [];
      this.busy = false;
      const v = document.createElement('video');
      this.hevc = !!(v.canPlayType('video/mp4; codecs="hvc1.1.6.L120.90"') || v.canPlayType('video/mp4; codecs="hev1.1.6.L93.B0"'));
      sp.onMediaProgress(({ id, progress }) => { this.progress.set(id, progress); this.onChange(); });
      sp.mediaAvailable().then(ok => { this.available = ok; });
      sp.mediaHw().then(enc => { this.encoder = enc || 'libx264 (software)'; });
    }
    get targetRate() { return this.app.show.settings.sampleRate || 48000; }
    onChange() {
      for (const id of this.progress.keys()) { const c = this.app.find(id); if (c) this.app.renderRow(c); }
      if (this.table) this.renderTable();
    }

    async probe(file, force) {
      if (!force && this.info.has(file)) return this.info.get(file);
      const r = await sp.mediaProbe(file);
      this.info.set(file, r);
      return r;
    }

    // What has to change for this cue's file to play here (and match the show sample rate).
    assess(cue, info) {
      const out = { ok: true, reasons: [], video: null, audio: null, sr: false, audioOnly: false };
      if (!info || !info.ok) { out.ok = false; out.unreadable = true; out.reasons.push(info ? info.error : 'not probed'); return out; }
      const fmt = info.container.split(',');
      const iso = fmt.includes('mov') || fmt.includes('mp4');
      const mkv = fmt.includes('matroska') || fmt.includes('webm');
      const containerOk = iso || mkv || ['wav', 'mp3', 'aac', 'flac', 'ogg'].some(x => fmt.includes(x));
      const v = cue.type === 'video' ? info.video : null;
      const several = (info.audioTracks || []).length > 1 && cue.type === 'video';
      const picked = several && cue.soundTrack > 0 ? info.audioTracks[cue.soundTrack] : null;
      const a = picked || info.audio;
      out.audioTrack = a;
      out.audioOnly = !v;
      // A still picture the player cannot show itself (TIFF, Photoshop, camera formats) becomes a PNG.
      if (cue.type === 'image') {
        out.audioOnly = false; out.image = true;
        out.ok = !STILLS.test(cue.file);
        if (!out.ok) out.reasons.push(`${cue.file.split('.').pop().toUpperCase()} pictures are not supported`);
        return out;
      }
      let videoOk = true;
      if (v) {
        const native = (v.codec === 'h264' && /^(yuv420p|yuvj420p)$/.test(v.pix)) || ['vp8', 'vp9', 'av1'].includes(v.codec) || (v.codec === 'hevc' && this.hevc && !v.alpha);
        videoOk = native;
        if (!native) out.reasons.push(v.codec === 'h264' ? `H.264 ${v.pix} (10-bit/4:2:2) not supported` : `${v.codec.toUpperCase()} video not supported`);
        // Transparency is kept only on demand: undecided files wait for the operator's choice.
        out.alpha = !!v.alpha;
        const nativeAlpha = ['vp8', 'vp9'].includes(v.codec) && mkv;
        // Already transparent and playable (WebM VP8/VP9 alpha): plays as it is; Flatten stays available.
        if (v.alpha && !cue.alpha && nativeAlpha) out.keepAlphaNative = true;
        else if (v.alpha && !cue.alpha) { out.alphaPending = true; out.reasons.unshift('Has transparency — choose Keep or Flatten'); }
        else if (v.alpha && cue.alpha === 'keep' && !nativeAlpha) { videoOk = false; out.keepAlpha = true; if (native) out.reasons.push('Transparency needs WebM (VP9 alpha)'); }
        else if (v.alpha && cue.alpha === 'flatten') { videoOk = false; out.flattenAlpha = true; if (native) out.reasons.push('Flatten transparency'); }
        if (v.alpha && cue.alpha === 'keep' && nativeAlpha) out.keepAlphaNative = true;
        if (v.interlaced) { videoOk = false; out.deinterlace = true; out.reasons.push(`Interlaced (${v.height}i) — deinterlace`); }
        if (v.hdr) { videoOk = false; out.hdr = true; out.reasons.push(`HDR (${v.transfer === 'arib-std-b67' ? 'HLG' : 'PQ'}) — convert to SDR`); }
        if (v.vfr) { videoOk = false; out.cfr = v.fps; out.reasons.push('Variable frame rate — make constant'); }
        // Not 16:9 (4:3 VHS, portrait phone, scope…) and a frame shape is chosen in Media Tools.
        const shape = this.app.show.settings.frameShape || 'keep';
        const dar = v.dar || (v.height ? v.width * (v.sar || 1) / v.height : 0);
        if (shape !== 'keep' && dar && Math.abs(dar - 16 / 9) > 0.02) {
          videoOk = false; out.shape = shape;
          out.reasons.push(`${ratioName(dar)} picture — ${SHAPES[shape].toLowerCase()} to 16:9`);
        }
      }
      let audioOk = true;
      if (a) {
        if (fmt.includes('wav')) audioOk = /^pcm_(s16le|s24le|s32le|f32le|u8)$/.test(a.codec);
        else if (iso) audioOk = ['aac', 'mp3', 'opus', 'flac'].includes(a.codec);
        else if (mkv) audioOk = ['aac', 'mp3', 'opus', 'vorbis', 'flac'].includes(a.codec);
        else audioOk = ['mp3', 'aac', 'flac', 'vorbis', 'opus'].includes(a.codec);
        if (!audioOk) out.reasons.push(`${a.codec} audio not supported in ${fmt[0]}`);
        // Separate mono tracks (camera / recorder ProRes): Chromium would play only the first one.
        if (a.monoPair && !picked) { audioOk = false; out.mergeMono = true; out.reasons.push(`2 mono audio tracks — merge to stereo`); }
        if (picked) { audioOk = false; out.reasons.push(`Sound track ${cue.soundTrack + 1} chosen`); } // Chromium plays only the first one
        out.sr = !!a.sampleRate && a.sampleRate !== this.targetRate;
      }
      if (!containerOk) out.reasons.push(`${fmt[0].toUpperCase()} container not supported`);
      out.ok = videoOk && audioOk && containerOk && !out.alphaPending;
      out.video = v ? (videoOk ? 'copy' : 'encode') : null;
      out.audioFix = !audioOk || !containerOk;
      return out;
    }

    // Playing a file that isn't converted yet (e.g. camera 4:2:2 10-bit H.264): Chromium may still open
    // it, but only with software decoding — measured 40 % dropped frames on a 4K50 file vs 0 % converted.
    // Warn once per file per session (never blocks playback).
    warnPlayback(cue) {
      if (cue.type !== 'video') return;
      this.warned = this.warned || new Set();
      if (this.warned.has(cue.file)) return;
      if (this.progress.has(cue.id)) { this.warned.add(cue.file); this.app.toast(`"${cue.name}" is still converting — playing the original, which may stutter. The converted copy is used automatically when it's ready.`, 'error'); return; }
      const info = this.info.get(cue.file);
      if (!info || !info.ok || !info.video) return;
      const as = this.assess(cue, info);
      if (as.ok || as.alphaPending || as.unreadable) return;
      const heavy = ['h264', 'hevc', 'prores', 'dnxhd'].includes(info.video.codec) && !/^(yuv420p|yuvj420p)$/.test(info.video.pix);
      this.warned.add(cue.file);
      if (heavy || info.video.height > 1200) this.app.toast(`"${cue.name}" (${this.describe(info).video}) plays without hardware decoding and may stutter — convert it in Media Tools (Ctrl+M) before the show.`, 'error');
    }

    // Files with transparency: ask once per batch — keep it (WebM VP9 alpha) or flatten it on black.
    async askAlpha(cues) {
      const pending = [];
      for (const c of cues) { const info = this.info.get(c.file); if (info && info.ok && info.video && info.video.alpha && !c.alpha) pending.push(c); }
      if (!pending.length) return;
      const names = pending.slice(0, 6).map(c => `• ${c.name}`).join('\n') + (pending.length > 6 ? `\n… and ${pending.length - 6} more` : '');
      const r = await sp.confirm({
        message: `${pending.length} file${pending.length > 1 ? 's have' : ' has'} transparency (alpha)`,
        detail: `${names}\n\nKeep transparency: plays over the layers below it (converted to WebM VP9 with alpha if needed — slower to convert, heavier to play).\nFlatten: normal video, transparent areas become black (lightest, recommended unless you layer it).\n\nYou can change this per cue later in Media Tools.`,
        buttons: ['Flatten (normal video)', 'Keep transparency', 'Decide later'],
      });
      if (r === 2) return;
      const choice = r === 1 ? 'keep' : 'flatten';
      M.walk(this.app.show.cues, c => { if (pending.some(p => p.file === c.file) && !c.alpha) c.alpha = choice; });
      this.app.docChanged();
    }
    setSoundTrack(cue, n) {
      const file = cue.file, orig = cue.originalFile || file;
      M.walk(this.app.show.cues, c => { if (c.file === file) { c.soundTrack = n; c.file = orig; } });
      this.app.docChanged();
      this.probe(orig).then(() => { this.renderTable(); if (!this.assess(cue, this.info.get(orig)).ok) this.enqueue(cue, false); });
    }
    setAlpha(cue, choice) {
      const file = cue.file;
      M.walk(this.app.show.cues, c => {
        if (c.file !== file) return;
        // Changing your mind after a conversion: go back to the original and convert that.
        if (c.originalFile && c.alpha && c.alpha !== choice) { c.file = c.originalFile; this.app.renderRow(c); }
        c.alpha = choice;
      });
      if (cue.file !== file) this.probe(cue.file).then(() => this.renderTable());
      this.app.docChanged();
      this.renderTable();
    }

    describe(info) {
      if (!info || !info.ok) return { fmt: '?', video: '', audio: '' };
      const v = info.video, a = info.audio;
      return {
        fmt: info.container.split(',')[0].toUpperCase(),
        video: v ? [`${v.codec.toUpperCase()} ${v.width}×${v.height}`, v.fps ? Math.round(v.fps * 100) / 100 + 'fps' : '', /10|12/.test(v.pix) ? '10-bit' : '',
          v.alpha ? 'α' : '', v.interlaced ? 'interlaced' : '', v.hdr ? 'HDR' : '', v.vfr ? 'VFR' : ''].filter(Boolean).join(' ') : '',
        audio: a ? `${a.codec} ${a.sampleRate ? (a.sampleRate / 1000) + 'k' : ''} ${a.channels}ch` : '',
      };
    }

    // Build the FFmpeg job for a cue. conform = also resample audio to the show rate.
    job(cue, info, as, conform, lighter) {
      const needAudio = as.audioFix || (conform && as.sr);
      if (as.alphaPending) return null; // wait for Keep / Flatten
      if (as.ok && !needAudio && !lighter) return null;
      const sr = conform && as.sr ? this.targetRate : null;
      const src = dirOf(cue.file);
      const sep = cue.file.includes('\\') ? '\\' : '/'; // Windows or macOS path
      const dir = /[\\/](ShowPlayer|Flashback Player|StageBay) Converted$/i.test(src) ? src : src + sep + 'StageBay Converted'; // (old folder name still recognised)
      if (as.image) return { image: true, input: cue.file, output: `${dir}${sep}${baseOf(cue.file)}.png` };
      const a = as.audioTrack;
      if (as.audioOnly) {
        return { audioOnly: true, input: cue.file, output: `${dir}${sep}${baseOf(cue.file)}${sr ? '-' + sr / 1000 + 'k' : ''}.wav`, sampleRate: sr || (a && a.sampleRate) || null, duration: info.duration };
      }
      const v = info.video;
      if (as.keepAlpha) {
        return {
          input: cue.file, output: `${dir}${sep}${baseOf(cue.file)}-alpha${as.deinterlace ? '-p' : ''}${as.hdr ? '-sdr' : ''}${a && a.track > 0 ? `-sound${a.track + 1}` : ''}.webm`, keepAlpha: true, aIndex: a ? a.index : null,
          video: 'encode', vcodec: v.codec, audio: a ? 'encode' : null, height: v.height, duration: info.duration,
          deinterlace: as.deinterlace, hdr: as.hdr, transfer: v ? v.transfer : '', matrix: v ? v.matrix : '', width: v ? v.width : null, cfr: as.cfr || null, sar: v.sar, shape: as.shape, ...dispSize(v),
        };
      }
      const video = lighter ? 'encode' : as.video;
      const audio = !a ? null : (!needAudio && ['aac', 'mp3'].includes(a.codec)) ? 'copy' : 'encode';
      const tags = [video === 'encode' ? '-h264' : '', lighter ? '-1080' : '', as.deinterlace ? '-p' : '', as.hdr ? '-sdr' : '', as.flattenAlpha ? '-flat' : '', as.shape ? '-169' + as.shape : '', a && a.track > 0 ? `-sound${a.track + 1}` : '', sr ? '-' + sr / 1000 + 'k' : ''].join('');
      return {
        input: cue.file, output: `${dir}${sep}${baseOf(cue.file)}${tags}.mp4`,
        video, vcodec: v && v.codec, audio, sampleRate: sr || (a && audio === 'encode' ? a.sampleRate : null),
        height: v ? v.height : 1080, duration: info.duration,
        deinterlace: as.deinterlace, hdr: as.hdr, transfer: v ? v.transfer : '', matrix: v ? v.matrix : '', width: v ? v.width : null, cfr: as.cfr || null, flattenAlpha: as.flattenAlpha, maxHeight: lighter ? 1080 : null,
        sar: v ? v.sar : 1, shape: as.shape, ...dispSize(v), mergeMono: !!as.mergeMono, vIndex: v ? v.index : null, aIndex: a ? a.index : null,
      };
    }

    // Called after files are added / a show is opened.
    async check(cues, { auto }) {
      if (!this.available) return;
      const todo = [];
      for (const c of cues) {
        if (!c.file || (c.type !== 'video' && c.type !== 'audio' && !(c.type === 'image' && STILLS.test(c.file)))) continue;
        const info = await this.probe(c.file);
        // An MP4 or MOV may hold only sound: it is then a sound cue, with no empty picture on the output.
        if (auto && c.type === 'video' && info.ok && !info.video && info.audio) {
          const { id, file, name, number } = c;
          for (const k of Object.keys(c)) delete c[k];
          Object.assign(c, M.createCue('audio', { file, name, number }), { id });
          this.app.renderRow(c); this.app.docChanged();
          if (this.app.selection.has(id)) this.app.inspector.render();
        }
        if (info.ok && !c.duration) { c.duration = info.duration; this.app.renderRow(c); }
        const as = this.assess(c, info);
        if (!as.ok && !as.unreadable) todo.push(c);
      }
      if (!todo.length) return;
      if (auto && this.app.show.settings.autoConvert !== false) {
        await this.askAlpha(todo);
        for (let i = todo.length - 1; i >= 0; i--) { const as = this.assess(todo[i], this.info.get(todo[i].file)); if (as.ok || as.alphaPending) todo.splice(i, 1); }
        if (!todo.length) { this.renderTable(); return; }
      }
      if (auto && this.app.show.settings.autoConvert !== false) {
        this.app.toast(`Converting ${todo.length} file(s) so they play reliably (${todo.map(c => c.name).join(', ')})…`);
        todo.forEach(c => this.enqueue(c, false));
      } else {
        this.app.toast(`${todo.length} file(s) can't play natively — open Media Tools to convert them.`, 'error');
      }
    }

    enqueue(cue, conform, lighter = false) {
      if (this.queue.some(q => q.cue === cue) || this.progress.has(cue.id)) return;
      this.queue.push({ cue, conform, lighter });
      this.progress.set(cue.id, 0);
      this.onChange();
      this.pump();
    }

    async pump() {
      if (this.busy) return;
      this.busy = true;
      while (this.queue.length) {
        const { cue, conform, lighter } = this.queue.shift();
        const info = await this.probe(cue.file);
        const as = this.assess(cue, info);
        const job = this.job(cue, info, as, conform, lighter);
        if (!job) { this.progress.delete(cue.id); continue; }
        job.id = cue.id;
        const exists = await sp.mediaExists(job.output);
        const r = exists ? { ok: true, output: job.output, reused: true } : await sp.mediaConvert(job);
        this.progress.delete(cue.id);
        if (r.ok) {
          // Relink every cue that used the original file.
          const orig = cue.file;
          M.walk(this.app.show.cues, c => { if (c.file === orig) { c.originalFile = c.originalFile || orig; c.file = r.output; this.app.missing.delete(c.id); } });
          const ni = await this.probe(r.output, true);
          M.walk(this.app.show.cues, c => { if (c.file === r.output && ni.ok) { c.duration = ni.duration; this.app.renderRow(c); } });
          this.app.docChanged();
          this.app.toast(`${r.reused ? 'Using converted' : 'Converted'}: ${cue.name}${r.encoder && r.encoder !== 'copy' ? ` (${r.encoder})` : ''}${r.note ? ` — ${r.note}` : ''}`, r.note ? 'error' : 'ok');
        } else {
          this.app.toast(`Conversion failed for ${cue.name}: ${r.error}${r.log ? ` — full FFmpeg report saved to ${r.log}` : ''}`, 'error');
        }
        this.onChange();
        if (this.app.selection.has(cue.id)) this.app.inspector.render();
      }
      this.busy = false;
    }

    mediaCues() { const out = []; M.walk(this.app.show.cues, c => { if (c.file && (c.type === 'video' || c.type === 'audio')) out.push(c); }); return out; }

    // ---------- Media Tools window ----------
    async open() {
      const app = this.app;
      if (!this.available) {
        app.toast(/Mac/i.test(navigator.platform) ? 'Media Tools needs FFmpeg: install it with Homebrew (brew install ffmpeg), then restart StageBay Media Server.' : 'FFmpeg is missing from native/ffmpeg — Media Tools unavailable.', 'error');
        return;
      }
      const s = app.show.settings;
      const sr = h('select', { onchange: () => { s.sampleRate = parseInt(sr.value, 10); app.markDirty(); this.renderTable(); } },
        ...[44100, 48000, 96000].map(r => h('option', { value: String(r) }, `${r / 1000} kHz`)));
      sr.value = String(this.targetRate);
      const auto = h('input', { type: 'checkbox' }); auto.checked = s.autoConvert !== false;
      auto.addEventListener('change', () => { s.autoConvert = auto.checked; app.markDirty(); });
      this.countEls = { conv: h('span'), sr: h('span') };
      const shape = h('select', { title: 'Videos that are not 16:9 (4:3 VHS, portrait phone, scope…).\nKeep original shape: converted as they are; the cue\'s Display › Fit decides how they fill the screen.\nBlack bars: padded to 16:9 where pixels are missing.\nFill: scaled up to fill 16:9, the edges are cut.\nStretch: distorted to fill 16:9.',
        onchange: () => { s.frameShape = shape.value; app.markDirty(); this.renderTable(); } },
        ...Object.entries(SHAPES).map(([k, l]) => h('option', { value: k }, l)));
      shape.value = s.frameShape || 'keep';
      const body = h('div', { class: 'mbody media-tools' },
        h('div', { class: 'mt-head' },
          h('label', {}, 'Show sample rate ', sr),
          h('label', {}, 'Non-16:9 video ', shape),
          h('label', { class: 'inl' }, auto, ' Convert unsupported files automatically on import'),
          h('span', { class: 'grow' }),
          h('span', { class: 'dim' }, `Video encoder: ${this.encoder || '…'} · HEVC playback: ${this.hevc ? 'supported (hardware)' : 'not supported → converted to H.264'}`)),
        h('div', { class: 'mt-actions' },
          h('button', { class: 'pbtn', onclick: () => this.mediaCues().forEach(c => { const as = this.assess(c, this.info.get(c.file)); if (!as.ok && !as.unreadable && !as.alphaPending) this.enqueue(c, false); }) }, 'Convert unsupported ', this.countEls.conv),
          h('button', { class: 'sbtn', onclick: () => this.mediaCues().forEach(c => { const as = this.assess(c, this.info.get(c.file)); if ((as.sr || !as.ok) && !as.unreadable) this.enqueue(c, true); }) }, 'Conform sample rate ', this.countEls.sr),
          h('button', { class: 'sbtn', onclick: async () => { this.info.clear(); await this.scanAll(); } }, Icon.label('refresh', 'Re-check')),
          h('span', { class: 'dim' }, 'Also fixes interlaced (deinterlace), HDR (→ SDR) and variable-frame-rate video. Converted files go in a "StageBay Converted" folder next to the originals; originals are never changed.')),
        this.table = h('div', { class: 'mt-table' }));
      app.openModal('Media Tools', body);
      await this.scanAll();
    }
    async scanAll() {
      for (const c of this.mediaCues()) await this.probe(c.file);
      this.renderTable();
    }
    renderTable() {
      if (!this.table || !this.table.isConnected) { this.table = null; return; }
      const t = this.table;
      t.innerHTML = '';
      t.append(h('div', { class: 'mt-row head' }, h('span', {}, 'Cue'), h('span', {}, 'Format'), h('span', {}, 'Video'), h('span', {}, 'Audio'), h('span', {}, 'Status'), h('span')));
      let nConv = 0, nSr = 0;
      for (const c of this.mediaCues()) {
        const info = this.info.get(c.file);
        const as = this.assess(c, info);
        const d = this.describe(info);
        if (!as.ok && !as.unreadable && !as.alphaPending) nConv++;
        if (as.sr) nSr++;
        const p = this.progress.get(c.id);
        let status;
        if (p != null) status = h('span', { class: 'pill busy' }, `Converting ${Math.round(p * 100)}%`);
        else if (!info) status = h('span', { class: 'pill' }, 'checking…');
        else if (as.unreadable) status = h('span', { class: 'pill bad', title: as.reasons.join('; ') }, 'Unreadable');
        else if (as.alphaPending) status = h('span', { class: 'pill warn', title: as.reasons.join('; ') }, 'Transparency: choose →');
        else if (!as.ok) status = h('span', { class: 'pill bad', title: as.reasons.join('; ') }, as.reasons[0]);
        else if (as.sr) status = h('span', { class: 'pill warn' }, `${info.audio.sampleRate / 1000} kHz ≠ ${this.targetRate / 1000} kHz`);
        else status = h('span', { class: 'pill ok' }, `${c.originalFile ? 'OK (converted)' : 'OK'}${as.keepAlphaNative ? ' · transparent' : ''}`);
        // Transparent files: Keep / Flatten choice (only shown for files that have alpha).
        let act;
        if (as.alpha && p == null) {
          const s = h('select', { class: 'alpha-sel', title: 'Keep transparency (WebM VP9 alpha) or flatten it on black (normal video)', onchange: () => this.setAlpha(c, s.value) },
            h('option', { value: '' }, 'α: choose…'), h('option', { value: 'keep' }, 'α: Keep'), h('option', { value: 'flatten' }, 'α: Flatten'));
          s.value = c.alpha || (as.keepAlphaNative ? 'keep' : '');
          const go = h('button', { class: 'btn', disabled: as.alphaPending || as.ok, onclick: () => this.enqueue(c, as.sr) }, 'Convert');
          act = h('span', { class: 'mt-act' }, s, go);
        } else act = h('button', { class: 'btn', disabled: p != null || as.unreadable || (as.ok && !as.sr), onclick: () => this.enqueue(c, as.sr) }, as.ok ? 'Conform' : 'Convert');
        // Several sound tracks: the one that plays. The original file knows them, also after a conversion.
        const tracks = c.type === 'video' && ((this.info.get(c.originalFile || c.file) || info || {}).audioTracks || []);
        let sound = d.audio;
        if (tracks && tracks.length > 1 && p == null && !(info.audio && info.audio.monoPair && !c.soundTrack)) {
          sound = h('select', { class: 'alpha-sel', title: 'Sound track that plays', onchange: () => this.setSoundTrack(c, +sound.value) },
            ...tracks.map((a, i) => h('option', { value: String(i) }, `${i + 1}: ${[a.title, a.language, a.codec, `${a.channels}ch`].filter(Boolean).join(' ')}`)));
          sound.value = String(c.soundTrack || 0);
        }
        t.append(h('div', { class: 'mt-row' },
          h('span', { class: 'nm', title: c.file }, `${c.number ? c.number + ' · ' : ''}${c.name}`),
          h('span', {}, (c.file.split('.').pop() || d.fmt).toUpperCase()), h('span', { title: d.video }, d.video), h('span', {}, sound), status, act));
      }
      if (this.countEls) { this.countEls.conv.textContent = `(${nConv})`; this.countEls.sr.textContent = `(${nSr})`; }
    }
  }

  window.MediaTools = MediaTools;
})();
